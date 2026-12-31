//! Native services for the Apple silicon app. Keep OS values at the boundary.

use std::path::PathBuf;

pub const FONT_FILE: &str = "/System/Library/Fonts/Avenir Next.ttc";
pub const FOLDER: &str = "Library/Application Support/RubicCube";

pub fn save_folder() -> Option<PathBuf> {
    Some(std::env::home_dir()?.join(FOLDER))
}

/// Day, zero-based month, full year. A conversion failure has no display date.
pub fn local_date(at: u64) -> Option<(i32, usize, i32)> {
    let time = libc::time_t::try_from(at).ok()?;
    let mut local = std::mem::MaybeUninit::<libc::tm>::uninit();
    // SAFETY: time is readable and local is aligned writable storage. Both live
    // through the call. Success initialises the tm in that same storage.
    let local = unsafe {
        if libc::localtime_r(&time, local.as_mut_ptr()).is_null() {
            return None;
        }
        local.assume_init()
    };
    if !(0..12).contains(&local.tm_mon) || !(1..=31).contains(&local.tm_mday) {
        return None;
    }
    Some((local.tm_mday, local.tm_mon as usize, local.tm_year.checked_add(1900)?))
}

#[derive(Default)]
pub struct SystemInfo {
    pub version: Option<String>,
    pub chip: Option<String>,
    pub cores: Option<i32>,
}

#[cfg(target_os = "macos")]
mod system {
    use super::SystemInfo;
    use std::ffi::CStr;

    impl SystemInfo {
        pub fn read() -> Self {
            Self {
                version: text(c"kern.osproductversion"),
                chip: text(c"machdep.cpu.brand_string"),
                cores: value(c"hw.physicalcpu", &mut [0; 4]).and_then(cores),
            }
        }
    }

    fn value<'a>(name: &CStr, buffer: &'a mut [u8]) -> Option<&'a [u8]> {
        let mut size = buffer.len();
        // SAFETY: name is NUL-terminated. The writable buffer and its length
        // live through the synchronous read. A null new value forbids writes.
        let result = unsafe {
            libc::sysctlbyname(
                name.as_ptr(),
                buffer.as_mut_ptr().cast(),
                &mut size,
                std::ptr::null_mut(),
                0,
            )
        };
        if result != 0 {
            return None;
        }
        buffer.get(..size)
    }

    fn cores(data: &[u8]) -> Option<i32> {
        let count = i32::from_ne_bytes(data.try_into().ok()?);
        (count > 0).then_some(count)
    }

    fn text(name: &CStr) -> Option<String> {
        parse_text(value(name, &mut [0; 128])?)
    }

    fn parse_text(data: &[u8]) -> Option<String> {
        let text = CStr::from_bytes_until_nul(data).ok()?.to_str().ok()?.trim();
        (!text.is_empty() && !text.contains(char::is_control)).then(|| text.to_owned())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn unknown_keys_and_short_buffers_are_unavailable() {
            assert_eq!(text(c"rubiccube.nothing"), None);
            assert_eq!(value(c"hw.physicalcpu", &mut [0; 1]), None);
        }

        #[test]
        fn malformed_system_values_are_unavailable() {
            for invalid in [b"no terminator".as_slice(), b"\xFF\0", b" \0", b"A\nB\0"] {
                assert_eq!(parse_text(invalid), None);
            }
            assert_eq!(parse_text(b" Apple M4 \0").as_deref(), Some("Apple M4"));
            assert_eq!(cores(&[1, 2]), None);
            assert_eq!(cores(&0i32.to_ne_bytes()), None);
            assert_eq!(cores(&(-1i32).to_ne_bytes()), None);
            assert_eq!(cores(&8i32.to_ne_bytes()), Some(8));
        }
    }
}

#[cfg(not(target_os = "macos"))]
impl SystemInfo {
    pub fn read() -> Self {
        Self::default()
    }
}

pub fn solver() -> cube::Solver {
    let solver = cube::Solver::new();
    #[cfg(target_os = "macos")]
    let solver = solver.with_worker_start(request_interactive_priority);
    solver
}

#[cfg(target_os = "macos")]
fn request_interactive_priority() {
    // SAFETY: this changes only the calling scoped search thread. The class
    // is a Darwin constant and zero is a valid relative priority.
    let class = libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE;
    let status = unsafe { libc::pthread_set_qos_class_self_np(class, 0) };
    if status != 0 {
        // The worker can always continue at its inherited priority.
        bevy::log::debug!("Search priority unchanged (pthread error {status})");
    }
}

/// Every screen in points with y down from the top of the first one, and the
/// scale by which winit divides the position of a new window.
#[cfg(all(feature = "script", target_os = "macos"))]
pub fn screens() -> (Vec<bevy::math::Rect>, f32) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSScreen;

    let Some(main) = MainThreadMarker::new() else { return (Vec::new(), 1.0) };
    let frames: Vec<_> = NSScreen::screens(main).iter().map(|screen| screen.frame()).collect();
    // AppKit measures y up from the bottom of the first screen.
    let height = frames.first().map_or(0.0, |frame| frame.size.height);
    let screens = frames.iter().map(|frame| {
        let (x, y) = (frame.origin.x, height - frame.origin.y - frame.size.height);
        let (right, bottom) = (x + frame.size.width, y + frame.size.height);
        bevy::math::Rect::new(x as f32, y as f32, right as f32, bottom as f32)
    });
    let scale = NSScreen::mainScreen(main).map_or(1.0, |screen| screen.backingScaleFactor());
    (screens.collect(), scale as f32)
}

#[cfg(all(feature = "script", not(target_os = "macos")))]
pub fn screens() -> (Vec<bevy::math::Rect>, f32) {
    (Vec::new(), 1.0)
}

/// Queue the same AppKit action as Cmd-Q, outside the current Bevy frame.
#[cfg(all(feature = "script", target_os = "macos"))]
pub fn request_termination() -> bool {
    use objc2::{MainThreadMarker, sel};
    use objc2_app_kit::NSApplication;
    use objc2_foundation::NSObjectNSThreadPerformAdditions;

    let Some(main) = MainThreadMarker::new() else { return false };
    let app = NSApplication::sharedApplication(main);
    // SAFETY: NSApplication implements terminate: with one nullable sender
    // and no return value. The main event loop owns the shared application.
    unsafe {
        app.performSelectorOnMainThread_withObject_waitUntilDone(sel!(terminate:), None, false);
    }
    true
}

#[cfg(all(feature = "script", not(target_os = "macos")))]
pub fn request_termination() -> bool {
    false
}
