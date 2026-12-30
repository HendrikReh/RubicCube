//! macOS system sleep and focus changes are distinct. Handle both before
//! input so an OS-generated button release cannot commit an unfinished drag.

use crate::game::Game;
use crate::input::Hand;
use crate::puzzle::Puzzle;
use bevy::prelude::*;
use bevy::window::WindowFocused;
use std::time::Duration;

#[derive(Message)]
pub struct Slept(pub Duration);

pub fn interruptions(
    mut focus: MessageReader<WindowFocused>,
    mut sleep: MessageReader<Slept>,
    mut game: ResMut<Game>,
    mut hand: ResMut<Hand>,
    mut puzzle: ResMut<Puzzle>,
) {
    // Drain both streams even if focus is lost and regained within one frame.
    let mut blurred = false;
    for event in focus.read() {
        blurred |= !event.focused;
    }
    let longest = sleep.read().map(|event| event.0).max().unwrap_or_default();
    let interrupted = longest >= Duration::from_secs(1);
    if interrupted {
        game.session.interrupt();
    }
    if interrupted || blurred {
        *hand = Hand::Free;
        puzzle.cancel_drag();
    }
}

#[cfg(target_os = "macos")]
pub mod mac {
    use super::*;

    /// Read the continuous clock between two uptime readings. See the Darwin
    /// clock_gettime(3) descriptions of CLOCK_MONOTONIC_RAW and CLOCK_UPTIME_RAW.
    #[derive(Clone, Copy)]
    pub struct Sample {
        before: Duration,
        continuous: Duration,
        after: Duration,
    }

    fn clock(id: libc::clockid_t) -> Option<Duration> {
        let mut time = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: Only the supported Darwin clock IDs below are used. The
        // aligned, writable timespec lives through this synchronous call.
        if unsafe { libc::clock_gettime(id, &mut time) } != 0
            || !(0..1_000_000_000).contains(&time.tv_nsec)
        {
            return None;
        }
        Some(Duration::new(time.tv_sec.try_into().ok()?, time.tv_nsec as u32))
    }

    impl Sample {
        fn read() -> Option<Self> {
            Some(Self {
                before: clock(libc::CLOCK_UPTIME_RAW)?,
                continuous: clock(libc::CLOCK_MONOTONIC_RAW)?,
                after: clock(libc::CLOCK_UPTIME_RAW)?,
            })
        }

        fn slept_since(self, prior: Self) -> Duration {
            // Different epochs. Subtract intervals only. Using the widest
            // awake interval excludes preemption between the clock reads.
            let elapsed = self.continuous.saturating_sub(prior.continuous);
            let awake = self.after.saturating_sub(prior.before);
            elapsed.saturating_sub(awake)
        }
    }

    pub fn sample(mut previous: Local<Option<Sample>>, mut events: MessageWriter<Slept>) {
        let current = Sample::read();
        if let (Some(prior), Some(now)) = (*previous, current) {
            let slept = now.slept_since(prior);
            if !slept.is_zero() {
                events.write(Slept(slept));
            }
        }
        // An unavailable sample breaks the interval. Never infer sleep from
        // frame length or changes to the calendar clock.
        *previous = current;
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn sampler_distinguishes_sleep_from_delayed_frames_and_read_preemption() {
            let s = Duration::from_secs;
            let prior = Sample { before: s(1), continuous: s(501), after: s(1) };
            let long_frame = Sample { before: s(61), continuous: s(561), after: s(61) };
            assert_eq!(long_frame.slept_since(prior), Duration::ZERO);
            let sleep = Sample { continuous: s(563), ..long_frame };
            assert_eq!(sleep.slept_since(prior), s(2));
            let delayed = Sample { before: s(1), continuous: s(501), after: s(5) };
            assert_eq!(long_frame.slept_since(delayed), Duration::ZERO);
        }

        #[test]
        fn native_clocks_are_available_and_monotonic() {
            let first = Sample::read().expect("Darwin clock readings");
            let second = Sample::read().expect("Darwin clock readings");
            assert!(second.before >= first.after);
            assert!(second.continuous >= first.continuous);
        }
    }
}
