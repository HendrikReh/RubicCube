//! The About dialog: which version this is, what it runs on and whose it is.

use super::widgets::*;
use crate::actions::{Action, Screen};
use crate::{save, theme};
use bevy::asset::load_embedded_asset;
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use std::ffi::CStr;

/// Half the size of the picture, which is made for Retina displays.
const ICON_SIZE: f32 = 128.0;

#[derive(Component)]
pub struct Dialog;

/// What the dialog says, collected once.
#[derive(Resource)]
pub struct Facts {
    icon: Handle<Image>,
    technical: Vec<(&'static str, String)>,
}

pub fn prepare(
    mut commands: Commands,
    assets: Res<AssetServer>,
    graphics: Option<Res<RenderAdapterInfo>>,
) {
    let graphics = graphics.map(|g| format!("{:?}", g.backend));
    commands.insert_resource(Facts {
        icon: load_embedded_asset!(&*assets, "../../assets/textures/icon.png"),
        technical: technical(graphics),
    });
}

fn technical(graphics: Option<String>) -> Vec<(&'static str, String)> {
    let cores = system_number(c"hw.physicalcpu").map(|n| format!("{n} cores"));
    let chip = [system_text(c"machdep.cpu.brand_string"), cores];
    [
        ("Chip", Some(chip.into_iter().flatten().collect::<Vec<_>>().join(", "))),
        ("System", system_text(c"kern.osproductversion").map(|v| format!("macOS {v}"))),
        ("Graphics", graphics),
        ("Engine", Some(concat!("Bevy ", env!("BEVY_VERSION")).to_owned())),
        ("Language", Some(concat!("Rust ", env!("RUST_VERSION")).to_owned())),
        ("Solver", Some("Kociemba's two-phase method".to_owned())),
        ("Made with", Some("Blender for the models, synthesised sounds".to_owned())),
        ("Scores", Some(format!("~/{}", save::FOLDER))),
        // Only there once the package says where it is.
        ("Source", Some(env!("CARGO_PKG_REPOSITORY").replace("https://", ""))),
    ]
    .into_iter()
    .filter_map(|(label, value)| Some((label, value.filter(|v| !v.is_empty())?)))
    .collect()
}

/// "Version 0.1.0 (9216a58)", with the commit it was built from.
fn version() -> String {
    let version = env!("CARGO_PKG_VERSION");
    match env!("BUILD") {
        "" => format!("Version {version}"),
        build => format!("Version {version} ({build})"),
    }
}

/// Opens or closes the dialog when that has changed.
pub fn toggle(
    mut commands: Commands,
    screen: Res<Screen>,
    facts: Res<Facts>,
    dialog: Query<Entity, With<Dialog>>,
) {
    if screen.about == !dialog.is_empty() {
        return;
    }
    for dialog in &dialog {
        commands.entity(dialog).despawn();
    }
    if screen.about {
        commands
            .spawn((
                Dialog,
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
            .with_children(|layer| draw(layer, &facts));
    }
}

fn draw(layer: &mut ChildSpawnerCommands, facts: &Facts) {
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
                width: px(520),
                flex_direction: FlexDirection::Column,
                row_gap: px(18),
                padding: UiRect { left: px(24), right: px(24), top: px(18), bottom: px(24) },
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(18)),
                ..default()
            },
            BackgroundColor(theme::PANEL),
            BorderColor::all(theme::LINE),
            BoxShadow::new(Color::BLACK.with_alpha(0.45), px(0), px(14), px(0), px(44)),
        ))
        .with_children(|dialog| {
            draw_name(dialog, facts);
            card(dialog, |card| draw_table(card, &facts.technical));
            dialog
                .spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|bottom| {
                    bottom.spawn(column(px(3))).with_children(|legal| {
                        legal.spawn((
                            Text::new(env!("COPYRIGHT")),
                            theme::font(14.0, 600),
                            TextColor(theme::TEXT),
                        ));
                        legal.spawn((Text::new(env!("TERMS")), theme::note()));
                        legal.spawn((Text::new(env!("THANKS")), theme::note()));
                    });
                    button(bottom, "Close", Action::About(false), Style::Normal);
                });
        });
}

fn draw_name(dialog: &mut ChildSpawnerCommands, facts: &Facts) {
    dialog
        .spawn(Node { align_items: AlignItems::Center, column_gap: px(12), ..default() })
        .with_children(|top| {
            top.spawn((
                ImageNode::new(facts.icon.clone()),
                Node {
                    width: px(ICON_SIZE),
                    height: px(ICON_SIZE),
                    // The picture has a margin of its own.
                    margin: UiRect::left(px(-12)),
                    flex_shrink: 0.0,
                    ..default()
                },
            ));
            top.spawn(column(px(4))).with_children(|name| {
                name.spawn((
                    Text::new("RubicCube"),
                    theme::font(30.0, 700),
                    TextColor(theme::TEXT),
                ));
                name.spawn((Text::new(version()), theme::note()));
                name.spawn((
                    Text::new(env!("CARGO_PKG_DESCRIPTION")),
                    theme::body(),
                    Node { margin: UiRect::top(px(4)), ..default() },
                ));
            });
        });
}

fn draw_table(card: &mut ChildSpawnerCommands, technical: &[(&'static str, String)]) {
    card.spawn(Node {
        display: Display::Grid,
        grid_template_columns: vec![GridTrack::auto(), GridTrack::fr(1.0)],
        column_gap: px(22),
        row_gap: px(7),
        ..default()
    })
    .with_children(|table| {
        for (label, value) in technical {
            table.spawn((Text::new(*label), theme::font(14.0, 500), TextColor(theme::MUTED)));
            table.spawn((Text::new(value.clone()), theme::font(14.0, 600), TextColor(theme::TEXT)));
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
    fn says_what_it_runs_on() {
        let facts = technical(Some("Metal".into()));
        let labels: Vec<_> = facts.iter().map(|(label, _)| *label).collect();
        let expected = [
            "Chip",
            "System",
            "Graphics",
            "Engine",
            "Language",
            "Solver",
            "Made with",
            "Scores",
            "Source",
        ];
        let has_source = !env!("CARGO_PKG_REPOSITORY").is_empty();
        assert_eq!(labels, expected[..if has_source { 9 } else { 8 }]);
        let value = |label| &facts.iter().find(|(l, _)| *l == label).unwrap().1;
        assert!(value("Chip").contains("Apple") && value("Chip").ends_with(" cores"));
        assert!(value("System").starts_with("macOS 1") || value("System").starts_with("macOS 2"));
    }

    #[test]
    fn leaves_out_what_is_unknown() {
        assert_eq!(system_text(c"rubiccube.nothing"), None);
        assert_eq!(system_number(c"rubiccube.nothing"), None);
        assert!(technical(None).iter().all(|(label, _)| *label != "Graphics"));
    }

    #[test]
    fn names_version_and_owner() {
        assert!(version().starts_with(concat!("Version ", env!("CARGO_PKG_VERSION"))));
        assert!(env!("COPYRIGHT").starts_with('©'));
        assert!(env!("TERMS").contains("not for commercial purposes"));
        assert!(env!("THANKS").starts_with("Bevy is open source"));
    }
}
