//! Buttons, text and scrolling.

use crate::actions::{Action, Screen};
use crate::my_cube::{Reading, Workspace};
use crate::theme;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input_focus::InputFocus;
use bevy::picking::hover::{HoverMap, Hovered};
use bevy::picking::pointer::{PointerId, PointerLocation};
use bevy::prelude::*;
use bevy::ui::{InteractionDisabled, Pressed};
use bevy::ui_widgets::{Activate, ActivateOnPress, Button};

/// Background colours of a button in its three states.
#[derive(Component, Clone, Copy)]
pub struct Look {
    normal: Color,
    hovered: Color,
    pressed: Color,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// The one thing to do next.
    Primary,
    Normal,
    /// Like `Normal`, for buttons that lie on a card.
    Raised,
    /// Part of a group, and the one that is on.
    Selected,
    /// Only text until the pointer is on it.
    Quiet,
}

impl Style {
    fn look(self) -> Look {
        match self {
            Style::Primary => {
                Look { normal: theme::ACCENT, hovered: theme::ACCENT_HOVER, pressed: theme::ACCENT }
            }
            Style::Normal => Look {
                normal: theme::CARD,
                hovered: theme::CARD_HOVER,
                pressed: theme::CARD_PRESSED,
            },
            Style::Raised => Look {
                normal: theme::CARD_HOVER,
                hovered: theme::CARD_PRESSED,
                pressed: theme::LINE,
            },
            Style::Selected => Look {
                normal: theme::CARD_PRESSED,
                hovered: theme::CARD_PRESSED,
                pressed: theme::CARD_PRESSED,
            },
            Style::Quiet => Look {
                normal: Color::NONE,
                hovered: theme::CARD_HOVER,
                pressed: theme::CARD_PRESSED,
            },
        }
    }

    pub fn text(self) -> Color {
        if self == Style::Primary { theme::ON_ACCENT } else { theme::TEXT }
    }
}

/// Everything a button needs apart from its layout and content.
pub fn button_base(action: Action, style: Style) -> impl Bundle {
    let look = style.look();
    // Acting on the press keeps clicks from getting lost when the panel is
    // rebuilt between press and release.
    (action, Button, ActivateOnPress, Hovered::default(), look, BackgroundColor(look.normal))
}

/// Darkens what is behind a dialog. A click on it does `action`.
pub fn shade(action: Action) -> impl Bundle {
    let color = Color::BLACK.with_alpha(0.55);
    let look = Look { normal: color, hovered: color, pressed: color };
    (action, Button, ActivateOnPress, Hovered::default(), look, BackgroundColor(color))
}

/// One side of an unfolded cube, as a button. The one on display has a light
/// frame, which shows without telling colours apart.
pub fn plate(action: Action, selected: bool) -> impl Bundle {
    let normal = if selected { theme::MUTED } else { theme::PLASTIC };
    let hovered = if selected { theme::MUTED } else { theme::LINE };
    let look = Look { normal, hovered, pressed: theme::MUTED };
    (action, Button, ActivateOnPress, Hovered::default(), look, BackgroundColor(normal))
}

pub fn button_layout() -> Node {
    Node {
        padding: UiRect::axes(px(14), px(9)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        border_radius: BorderRadius::all(px(10)),
        ..default()
    }
}

pub fn button(parent: &mut ChildSpawnerCommands, label: &str, action: Action, style: Style) {
    button_if(parent, label, action, style, true);
}

pub fn button_if(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: Action,
    style: Style,
    enabled: bool,
) {
    let color = if enabled { style.text() } else { theme::MUTED.with_alpha(0.55) };
    let mut button = parent.spawn((
        button_base(action, style),
        button_layout(),
        children![button_label(label, theme::font(15.0, 600), color)],
    ));
    if !enabled {
        button.insert(InteractionDisabled);
    }
}

/// For the end of a dialog.
pub fn large_button(parent: &mut ChildSpawnerCommands, label: &str, action: Action, style: Style) {
    parent.spawn((
        button_base(action, style),
        Node { padding: UiRect::axes(px(18), px(13)), ..button_layout() },
        children![button_label(label, theme::font(17.0, 700), style.text())],
    ));
}

pub fn button_label(label: &str, font: TextFont, color: Color) -> impl Bundle {
    (Text::new(label), font, TextColor(color), TextLayout::no_wrap(), Pickable::IGNORE)
}

/// Things side by side that share the width.
pub fn row(parent: &mut ChildSpawnerCommands, content: impl FnOnce(&mut ChildSpawnerCommands)) {
    parent
        .spawn(Node {
            display: Display::Grid,
            grid_auto_flow: GridAutoFlow::Column,
            grid_auto_columns: vec![GridTrack::minmax(
                MinTrackSizingFunction::MinContent,
                MaxTrackSizingFunction::Fraction(1.0),
            )],
            column_gap: px(8),
            ..default()
        })
        .with_children(content);
}

/// A tinted box for what matters right now.
pub fn card(parent: &mut ChildSpawnerCommands, content: impl FnOnce(&mut ChildSpawnerCommands)) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(12),
                padding: UiRect::all(px(16)),
                border_radius: BorderRadius::all(px(14)),
                ..default()
            },
            BackgroundColor(theme::CARD),
        ))
        .with_children(content);
}

pub fn activate(
    event: On<Activate>,
    buttons: Query<&Action>,
    pointers: Query<(&PointerId, &PointerLocation)>,
    (screen, workspace, reading): (Res<Screen>, Res<Workspace>, Res<Reading>),
    mut actions: MessageWriter<Action>,
    mut focus: ResMut<InputFocus>,
) {
    if let Ok(action) = buttons.get(event.entity) {
        let mouse = pointers.iter().find(|(id, _)| id.is_mouse());
        let at = mouse.and_then(|(_, place)| Some(place.location()?.position));
        // My Cube and the way out put another button under the pointer.
        if !at.is_some_and(|at| reading.repeats(at, workspace.in_front(&screen))) {
            actions.write(*action);
        }
        // Otherwise the space bar would press this button again.
        focus.clear();
    }
}

pub fn paint(
    mut buttons: Query<(
        &Look,
        &Hovered,
        Has<Pressed>,
        Has<InteractionDisabled>,
        &mut BackgroundColor,
    )>,
) {
    for (look, hovered, pressed, disabled, mut background) in &mut buttons {
        let color = match (disabled, pressed, hovered.get()) {
            (true, ..) => look.normal,
            (_, true, _) => look.pressed,
            (_, _, true) => look.hovered,
            _ => look.normal,
        };
        background.set_if_neq(BackgroundColor(color));
    }
}

/// The wheel was turned over this node or one of its children.
#[derive(EntityEvent)]
#[entity_event(propagate, auto_propagate)]
pub struct Scroll {
    entity: Entity,
    amount: f32,
}

pub fn send_scroll(
    mut wheel: MessageReader<MouseWheel>,
    hover: Res<HoverMap>,
    nodes: Query<(), With<Node>>,
    mut commands: Commands,
) {
    for event in wheel.read() {
        let amount = match event.unit {
            MouseScrollUnit::Line => -event.y * 24.0,
            MouseScrollUnit::Pixel => -event.y,
        };
        let mut hits = hover.values().flat_map(|hits| hits.keys().copied());
        // One hit is enough; the event finds its way up to what scrolls.
        if let Some(entity) = hits.find(|e| nodes.contains(*e)) {
            commands.trigger(Scroll { entity, amount });
        }
    }
}

pub fn scroll(
    mut event: On<Scroll>,
    mut nodes: Query<(&mut ScrollPosition, &Node, &ComputedNode)>,
) {
    let Ok((mut position, node, computed)) = nodes.get_mut(event.entity) else { return };
    if node.overflow.y != OverflowAxis::Scroll {
        return;
    }
    let hidden = (computed.content_size().y - computed.size().y) * computed.inverse_scale_factor();
    position.y = (position.y + event.amount).clamp(0.0, hidden.max(0.0));
    event.propagate(false);
}
