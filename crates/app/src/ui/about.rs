//! The About dialog: which version this is, what it runs on and whose it is.

use super::widgets::*;
use crate::actions::{Action, Screen};
use crate::{save, theme};
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use cube::Face;
use std::ffi::CStr;

type Fact = (&'static str, String);

/// The open dialog, with what it says about copying.
#[derive(Component, PartialEq)]
pub struct Dialog {
    copied: Option<bool>,
}

/// What the dialog says, collected once.
#[cfg_attr(test, derive(Default))]
#[derive(Resource)]
pub struct Facts {
    shown: Vec<Fact>,
    report: String,
}

impl Facts {
    /// Says whether it worked.
    pub fn copy_report(&self, clipboard: &mut Clipboard) -> bool {
        // A script must not replace what the user has copied.
        if cfg!(feature = "script") {
            info!("copied:\n{}", self.report);
            return true;
        }
        let result = clipboard.set_text(self.report.as_str());
        if let Err(error) = &result {
            warn!("copying failed: {error}");
        }
        result.is_ok()
    }
}

pub fn prepare(mut commands: Commands, graphics: Option<Res<RenderAdapterInfo>>) {
    let graphics = graphics.map(|g| format!("{}, {:?}", g.name, g.backend));
    commands.insert_resource(Facts { shown: shown(graphics.clone()), report: report(graphics) });
}

/// At most one for every colour of the cube.
fn shown(graphics: Option<String>) -> Vec<Fact> {
    known([
        ("System", system()),
        ("Graphics", graphics),
        ("Engine", Some(concat!("Bevy ", env!("BEVY_VERSION"), ", written in Rust").to_owned())),
        ("Made with", Some("Blender for the models, synthesised sounds".to_owned())),
        ("Scores", Some(format!("~/{}", save::FOLDER))),
        ("Source", Some(env!("CARGO_PKG_REPOSITORY").replace("https://", ""))),
    ])
}

/// What helps to find a bug, and nothing about the user.
fn report(graphics: Option<String>) -> String {
    let cores = system_number(c"hw.physicalcpu").map(|n| format!("{n} cores"));
    let chip = [system_text(c"machdep.cpu.brand_string"), cores];
    let engine = concat!("Bevy ", env!("BEVY_VERSION"), ", Rust ", env!("RUST_VERSION"));
    let facts = known([
        ("System", system()),
        ("Chip", Some(chip.into_iter().flatten().collect::<Vec<_>>().join(", "))),
        ("Graphics", graphics),
        ("Engine", Some(engine.to_owned())),
    ]);
    let lines = facts.iter().map(|(label, value)| format!("{label}: {value}\n"));
    format!("RubicCube {}\n{}", version(), lines.collect::<String>())
}

fn known<const N: usize>(facts: [(&'static str, Option<String>); N]) -> Vec<Fact> {
    let known =
        |(label, value): (_, Option<String>)| Some((label, value.filter(|v| !v.is_empty())?));
    facts.into_iter().filter_map(known).collect()
}

fn system() -> Option<String> {
    system_text(c"kern.osproductversion").map(|v| format!("macOS {v}"))
}

/// "0.1.0 (9216a58)", with the commit it was built from.
fn version() -> String {
    let version = env!("CARGO_PKG_VERSION");
    #[cfg(feature = "script")]
    if crate::script::reference_scale().is_some() {
        return version.to_owned();
    }
    match env!("BUILD") {
        "" => version.to_owned(),
        build => format!("{version} ({build})"),
    }
}

/// Opens, closes or redraws the dialog when something has changed.
pub fn toggle(
    mut commands: Commands,
    screen: Res<Screen>,
    facts: Res<Facts>,
    dialogs: Query<(Entity, &Dialog)>,
) {
    let wanted = screen.about.then_some(Dialog { copied: screen.copied });
    if dialogs.iter().next().map(|(_, dialog)| dialog) == wanted.as_ref() {
        return;
    }
    for (dialog, _) in &dialogs {
        commands.entity(dialog).despawn();
    }
    let Some(dialog) = wanted else { return };
    let copied = dialog.copied;
    commands
        .spawn((
            dialog,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(1),
            Pickable::IGNORE,
        ))
        .with_children(|layer| draw(layer, &facts.shown, copied));
}

fn draw(layer: &mut ChildSpawnerCommands, facts: &[Fact], copied: Option<bool>) {
    // Keeps clicks away from everything below, and closes the dialog.
    layer.spawn((
        shade(Action::About(false)),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
    ));
    layer
        .spawn((
            Node {
                width: px(640),
                flex_direction: FlexDirection::Column,
                row_gap: px(24),
                padding: UiRect { left: px(40), right: px(40), top: px(28), bottom: px(36) },
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(18)),
                ..default()
            },
            BackgroundColor(theme::PANEL),
            BorderColor::all(theme::LINE),
            BoxShadow::new(Color::BLACK.with_alpha(0.45), px(0), px(14), px(0), px(44)),
        ))
        .with_children(|dialog| {
            draw_name(dialog);
            draw_facts(dialog, facts);
            dialog.spawn(column(px(3))).with_children(|legal| {
                legal.spawn((
                    Text::new(env!("COPYRIGHT")),
                    theme::font(14.0, 700),
                    TextColor(theme::TEXT),
                ));
                legal.spawn((
                    Text::new(env!("TERMS")),
                    theme::font(13.0, 500),
                    TextColor(theme::TEXT),
                ));
                legal.spawn((Text::new(env!("THANKS")), theme::note()));
            });
            row(dialog, |bottom| {
                let copy = match copied {
                    None => "Copy for a Bug Report",
                    Some(true) => "Copied",
                    Some(false) => "Could Not Copy",
                };
                large_button(bottom, "Close", Action::About(false), Style::Primary);
                large_button(bottom, copy, Action::CopyReport, Style::Normal);
            });
        });
}

fn draw_name(dialog: &mut ChildSpawnerCommands) {
    dialog.spawn(column(px(2))).with_children(|name| {
        name.spawn((Text::new("RubicCube"), theme::font(60.0, 800), TextColor(theme::TEXT)));
        name.spawn((
            Text::new(format!("Version {}", version())),
            theme::font(15.0, 700),
            TextColor(theme::MUTED),
            Node { margin: UiRect::top(px(-8)), ..default() },
        ));
        name.spawn((
            Text::new(env!("CARGO_PKG_DESCRIPTION")),
            theme::body(),
            Node { margin: UiRect::top(px(8)), ..default() },
        ));
    });
}

/// Every fact has a sticker of its own.
fn draw_facts(dialog: &mut ChildSpawnerCommands, facts: &[Fact]) {
    dialog
        .spawn(Node {
            display: Display::Grid,
            grid_template_columns: vec![GridTrack::auto(), GridTrack::auto(), GridTrack::fr(1.0)],
            align_items: AlignItems::Center,
            row_gap: px(8),
            ..default()
        })
        .with_children(|table| {
            for (face, (label, value)) in Face::ALL.into_iter().zip(facts) {
                table.spawn((
                    Node {
                        width: px(16),
                        height: px(16),
                        border_radius: BorderRadius::all(px(4)),
                        // Level with the letters, which sit above the middle.
                        margin: UiRect { right: px(12), bottom: px(2), ..default() },
                        ..default()
                    },
                    BackgroundColor(theme::sticker(face)),
                ));
                table.spawn((
                    Text::new(*label),
                    theme::font(14.0, 500),
                    TextColor(theme::MUTED),
                    Node { margin: UiRect::right(px(22)), ..default() },
                ));
                table.spawn((Text::new(value), theme::font(14.0, 700), TextColor(theme::TEXT)));
            }
        });
}

fn column(row_gap: Val) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap, ..default() }
}

/// A text that macOS knows about this computer.
fn system_text(name: &CStr) -> Option<String> {
    let mut value = [0u8; 128];
    let size = system_value(name, &mut value)?;
    let text = CStr::from_bytes_until_nul(&value[..size]).ok()?;
    Some(text.to_str().ok()?.trim().to_owned())
}

fn system_number(name: &CStr) -> Option<i32> {
    let mut value = [0u8; 4];
    (system_value(name, &mut value)? == value.len()).then(|| i32::from_ne_bytes(value))
}

/// Returns how much of `value` was filled in.
fn system_value(name: &CStr, value: &mut [u8]) -> Option<usize> {
    let mut size = value.len();
    // SAFETY: the name ends with a zero, and `size` says how much fits.
    let result = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            value.as_mut_ptr().cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (result == 0).then_some(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_a_colour_for_every_fact() {
        let facts = shown(Some("Apple M4 Pro, Metal".into()));
        let labels: Vec<_> = facts.iter().map(|(label, _)| *label).collect();
        assert_eq!(labels, ["System", "Graphics", "Engine", "Made with", "Scores", "Source"]);
        assert_eq!(labels.len(), Face::ALL.len());
        assert!(facts[0].1.starts_with("macOS "));
    }

    #[test]
    fn leaves_out_what_is_unknown() {
        assert_eq!(system_text(c"rubiccube.nothing"), None);
        assert_eq!(system_number(c"rubiccube.nothing"), None);
        assert!(shown(None).iter().all(|(label, _)| *label != "Graphics"));
        assert!(!report(None).contains("Graphics"));
    }

    #[test]
    fn reports_what_helps_with_a_bug() {
        let report = report(Some("Apple M4 Pro, Metal".into()));
        let lines: Vec<_> = report.lines().collect();
        assert_eq!(lines.len(), 5);
        assert!(lines[0].starts_with(concat!("RubicCube ", env!("CARGO_PKG_VERSION"))));
        assert!(lines[0].contains(env!("BUILD")));
        assert!(lines[1].starts_with("System: macOS "));
        assert!(lines[2].starts_with("Chip: Apple ") && lines[2].ends_with(" cores"));
        assert_eq!(lines[3], "Graphics: Apple M4 Pro, Metal");
        assert!(lines[4].starts_with("Engine: Bevy ") && lines[4].contains(", Rust "));
    }

    #[test]
    fn names_owner_and_licence() {
        let licence = include_str!("../../../../LICENSE");
        assert!(env!("TERMS").contains(licence.lines().next().unwrap()));
        assert!(licence.contains(&env!("COPYRIGHT").replace('©', "Copyright ©")));
        assert!(env!("THANKS").starts_with("Bevy is open source"));
    }
}
