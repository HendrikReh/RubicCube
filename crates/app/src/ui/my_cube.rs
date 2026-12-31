//! Widgets for the pages of My Cube, and painting with the pointer.

use super::arrow;
use super::panel::{Content, heading, note, text};
use super::widgets::*;
use crate::actions::{Action, Screen};
use crate::my_cube::{
    Block, Cell, Choice, Control, Editor, Intent, Move, Net, Page, Reading, Turned, UNFOLDED,
    Workspace,
};
use crate::theme;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::system::EntityCommands;
use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::window::{RequestRedraw, WindowEvent};
use cube::Face;

/// One of the nine large stickers, by its place among all 54.
#[derive(Component)]
pub struct Sticker(pub usize);

/// The button that Return presses.
#[derive(Component)]
pub struct Focused;

pub fn draw(parent: &mut ChildSpawnerCommands, page: &Page) {
    draw_blocks(parent, &page.blocks);
}

fn draw_blocks(parent: &mut ChildSpawnerCommands, blocks: &[Block]) {
    for block in blocks {
        match block {
            Block::Title(content) => {
                parent.spawn((Text::new(content), theme::title(), theme::long_words()));
            }
            Block::Heading(content) => heading(parent, content),
            Block::Text(content) => text(parent, content),
            Block::Name(content) => {
                parent.spawn((Text::new(content), theme::heading(), theme::long_words()));
            }
            Block::Note(content) => note(parent, content),
            Block::Warning(content) => {
                let look = (theme::font(14.0, 600), TextColor(theme::BAD), theme::long_words());
                parent.spawn((Text::new(content), look));
            }
            Block::Prompt { text, warning } => {
                let two_lines = Node { min_height: px(36), ..default() };
                parent.spawn(two_lines).with_children(|space| {
                    let mut line = space.spawn((Text::new(text), theme::note()));
                    if *warning {
                        line.insert((theme::font(13.0, 700), TextColor(theme::BAD)));
                    }
                });
            }
            Block::Field(before, after, example) => draw_field(parent, before, after, example),
            Block::Back(control) => {
                parent.spawn(Node { margin: UiRect::left(px(-14)), ..default() }).with_children(
                    |line| {
                        let layout =
                            Node { padding: UiRect::axes(px(14), px(3)), ..button_layout() };
                        labelled(line, control, layout, 14.0, theme::MUTED);
                    },
                );
            }
            Block::Row(controls) => row(parent, |line| {
                for control in controls {
                    labelled(line, control, button_layout(), 15.0, control.style.text());
                }
            }),
            Block::Swatches(choices) => draw_swatches(parent, choices),
            Block::Editor(editor) => draw_editor(parent, editor),
            Block::Moves(moves) => draw_moves(parent, moves),
            Block::Net(net) => draw_net(parent, net, 28.0),
            Block::Change(before, after) => {
                parent.spawn(Node { column_gap: px(24), ..default() }).with_children(|pair| {
                    for (caption, cells) in [("You entered", before), ("Suggested", after)] {
                        pair.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: px(6),
                            ..default()
                        })
                        .with_children(|side| {
                            side.spawn((side_layout(30.0), BackgroundColor(theme::PLASTIC)))
                                .with_children(|grid| {
                                    for cell in cells {
                                        draw_cell(grid, *cell, 30.0);
                                    }
                                });
                            note(side, caption);
                        });
                    }
                });
            }
            Block::Card(blocks) => card(parent, |inside| draw_blocks(inside, blocks)),
        }
    }
}

/// What every control has in common: its action, whether it works, and a ring
/// around it while it has the focus.
fn pressable<'a>(
    parent: &'a mut ChildSpawnerCommands,
    control: &Control,
    look: impl Bundle,
    layout: Node,
) -> EntityCommands<'a> {
    let mut button = parent.spawn((look, layout));
    if control.focused {
        button.insert((Focused, Outline::new(px(2), px(2), theme::TEXT)));
    }
    if !control.enabled {
        button.insert(bevy::ui::InteractionDisabled);
    }
    button
}

fn labelled(
    parent: &mut ChildSpawnerCommands,
    control: &Control,
    layout: Node,
    size: f32,
    color: Color,
) {
    let color = if control.enabled { color } else { theme::MUTED.with_alpha(0.55) };
    pressable(parent, control, button_base(control.action, control.style), layout)
        .with_child(button_label(&control.label, theme::font(size, 600), color));
}

/// The notation large enough for a glance from the cube in both hands.
fn draw_moves(parent: &mut ChildSpawnerCommands, moves: &[Move]) {
    if let [Move { notation, text, side: Some(side) }] = moves {
        parent
            .spawn(Node { align_items: AlignItems::Center, column_gap: px(18), ..default() })
            .with_children(|line| {
                line.spawn((
                    Text::new(notation),
                    theme::font(44.0, 700),
                    TextColor(theme::TEXT),
                    TextLayout::no_wrap(),
                ));
                draw_turned(line, side);
            });
        parent.spawn((Text::new(text), theme::body(), theme::long_words()));
        return;
    }
    let (size, width) = if moves.len() == 1 { (34.0, 64.0) } else { (20.0, 44.0) };
    parent
        .spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), ..default() })
        .with_children(|list| {
            for Move { notation, text, .. } in moves {
                list.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: px(12),
                    ..default()
                })
                .with_children(|line| {
                    line.spawn((
                        Node { width: px(width), flex_shrink: 0.0, ..default() },
                        Text::new(notation),
                        theme::font(size, 700),
                        TextColor(theme::TEXT),
                        TextLayout::no_wrap(),
                    ));
                    line.spawn((Text::new(text), theme::body(), theme::long_words()));
                });
            }
        });
}

/// The side as somebody sees it who looks straight at it, and the way it goes.
fn draw_turned(parent: &mut ChildSpawnerCommands, side: &Turned) {
    const AROUND: f32 = 100.0;
    let (image, flip_x) = match side.clockwise {
        1 => (arrow::QUARTER, false),
        3 => (arrow::QUARTER, true),
        _ => (arrow::HALF, false),
    };
    parent
        .spawn(Node {
            width: px(AROUND),
            height: px(AROUND),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|space| {
            space.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                ImageNode { image, flip_x, color: theme::TEXT, ..default() },
            ));
            space.spawn((side_layout(16.0), BackgroundColor(theme::PLASTIC))).with_children(
                |grid| {
                    for cell in side.cells {
                        draw_cell(grid, cell, 16.0);
                    }
                },
            );
        });
}

fn draw_field(parent: &mut ChildSpawnerCommands, before: &str, after: &str, example: &str) {
    let empty = before.is_empty() && after.is_empty();
    let (after, color) =
        if empty { (example, theme::MUTED.with_alpha(0.7)) } else { (after, theme::TEXT) };
    parent
        .spawn((
            Node {
                padding: UiRect::axes(px(12), px(10)),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BorderColor::all(theme::MUTED),
            BackgroundColor(theme::PLASTIC),
        ))
        .with_children(|line| {
            let font = theme::font(17.0, 600);
            line.spawn((
                Text::new(before),
                font.clone(),
                TextColor(theme::TEXT),
                theme::long_words(),
            ))
            .with_children(|text| {
                text.spawn((TextSpan::new("|"), font.clone(), TextColor(theme::MUTED)));
                text.spawn((TextSpan::new(after), font, TextColor(color)));
            });
        });
}

fn draw_swatches(parent: &mut ChildSpawnerCommands, choices: &[Choice]) {
    const TILE: f32 = 30.0;
    let columns = match choices.len() {
        8.. => 5,
        7 => 7,
        _ => 6,
    };
    parent
        .spawn(Node {
            display: Display::Grid,
            grid_template_columns: RepeatedGridTrack::flex(columns, 1.0),
            column_gap: px(4),
            row_gap: px(6),
            ..default()
        })
        .with_children(|grid| {
            for Choice { control, swatch, warning } in choices {
                let look = button_base(control.action, control.style);
                let layout = Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(2),
                    padding: UiRect::axes(px(2), px(5)),
                    border_radius: BorderRadius::all(px(9)),
                    ..default()
                };
                pressable(grid, control, look, layout).with_children(|choice| {
                    draw_cell(choice, Cell { swatch: *swatch, marked: false }, TILE);
                    let selected = control.style == Style::Selected;
                    let color = match (warning, selected) {
                        (true, _) => theme::BAD,
                        (_, true) => theme::TEXT,
                        _ => theme::MUTED,
                    };
                    let font = theme::font(13.0, 600);
                    choice.spawn(button_label(&control.label, font, color));
                });
            }
        });
}

/// The space between stickers has room for a ring around one of them.
fn gap(size: f32) -> f32 {
    (size * 0.14).round().max(1.0)
}

fn side_layout(size: f32) -> Node {
    Node {
        display: Display::Grid,
        grid_template_columns: RepeatedGridTrack::px(3, size),
        grid_template_rows: RepeatedGridTrack::px(3, size),
        column_gap: px(gap(size)),
        row_gap: px(gap(size)),
        padding: UiRect::all(px(gap(size))),
        border_radius: BorderRadius::all(px(size * 0.2)),
        ..default()
    }
}

fn draw_cell<'a>(
    parent: &'a mut ChildSpawnerCommands,
    cell: Cell,
    size: f32,
) -> EntityCommands<'a> {
    let paper = cell.swatch.map_or(theme::UNKNOWN, |swatch| swatch.color());
    let ink = theme::ink(paper);
    let mut tile = parent.spawn((
        Node {
            width: px(size),
            height: px(size),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(size * 0.18)),
            ..default()
        },
        BackgroundColor(paper),
        Pickable::IGNORE,
    ));
    if size < 20.0 {
        // Too small for a letter. The same side is next to it, large.
        if cell.marked {
            tile.with_child((
                Node { width: px(size * 0.45), height: px(size * 0.45), ..default() },
                BackgroundColor(ink),
                Pickable::IGNORE,
            ));
        }
        return tile;
    }
    // The question mark says the same as the ring, without a colour.
    let mut label: String = cell.swatch.map(|swatch| swatch.letter()).into_iter().collect();
    if cell.marked {
        label.push('?');
        tile.insert(Outline::new(px(2), px(1), theme::BAD));
    }
    tile.with_child((
        Text::new(label),
        theme::font((size * 0.46).round(), 700),
        TextColor(ink),
        TextLayout::no_wrap(),
        Pickable::IGNORE,
    ));
    tile
}

/// Column and row of a side's first sticker when the cube is unfolded.
fn unfolded(side: Face) -> (f32, f32) {
    match side {
        Face::U => (1.0, 0.0),
        Face::L => (0.0, 1.0),
        Face::F => (1.0, 1.0),
        Face::R => (2.0, 1.0),
        Face::B => (3.0, 1.0),
        Face::D => (1.0, 2.0),
    }
}

/// `width` is that of a sticker and the space next to it.
fn draw_net(parent: &mut ChildSpawnerCommands, net: &Net, width: f32) {
    let size = (width / 1.16).floor();
    let side_width = 3.0 * size + 4.0 * gap(size);
    let step = side_width + if width > 20.0 { 3.0 } else { 2.0 };
    parent
        .spawn(Node {
            width: px(3.0 * step + side_width),
            height: px(2.0 * step + side_width),
            flex_shrink: 0.0,
            ..default()
        })
        .with_children(|sheet| {
            for (side, control) in UNFOLDED.into_iter().zip(&net.sides) {
                let (column, row) = unfolded(side);
                let layout = Node {
                    position_type: PositionType::Absolute,
                    left: px(column * step),
                    top: px(row * step),
                    ..side_layout(size)
                };
                let look = plate(control.action, control.style == Style::Selected);
                pressable(sheet, control, look, layout).with_children(|grid| {
                    for cell in &net.cells[9 * side.index()..][..9] {
                        draw_cell(grid, *cell, size);
                    }
                });
            }
        });
}

fn draw_editor(parent: &mut ChildSpawnerCommands, editor: &Editor) {
    const SIZE: f32 = 46.0;
    let column = |row_gap: f32| Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(row_gap),
        ..default()
    };
    parent
        .spawn(Node { justify_content: JustifyContent::SpaceBetween, ..default() })
        .with_children(|both| {
            both.spawn(column(4.0)).with_children(|large| {
                // The neighbour that belongs above, so nobody copies a side turned.
                let paper = editor.above.color();
                large
                    .spawn((
                        Node {
                            height: px(18),
                            margin: UiRect::horizontal(px(gap(SIZE))),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border_radius: BorderRadius::all(px(4)),
                            ..default()
                        },
                        BackgroundColor(paper),
                    ))
                    .with_child((
                        Text::new(format!("{} above", editor.above.name())),
                        theme::font(13.0, 600),
                        TextColor(theme::ink(paper)),
                    ));
                large.spawn((side_layout(SIZE), BackgroundColor(theme::PLASTIC))).with_children(
                    |grid| {
                        for (i, cell) in editor.cells.iter().enumerate() {
                            let mut tile = draw_cell(grid, *cell, SIZE);
                            tile.insert((Sticker(editor.start + i), Pickable::default()));
                            if i == editor.cursor {
                                tile.insert(Outline::new(px(3), px(1), theme::TEXT));
                            }
                        }
                    },
                );
            });
            both.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..column(8.0) })
                .with_children(|small| {
                    draw_net(small, &editor.net, 13.0);
                    small.spawn(column(4.0)).with_children(|tools| {
                        note(tools, editor.hint);
                        row(tools, |tools| {
                            for tool in &editor.tools {
                                let layout =
                                    Node { padding: UiRect::axes(px(6), px(8)), ..button_layout() };
                                labelled(tools, tool, layout, 13.0, tool.style.text());
                            }
                        });
                    });
                });
        });
}

/// A stroke of the brush, from press to release.
#[derive(Default)]
pub struct Stroke {
    at: Option<Vec2>,
    /// The side that is being painted, and the sticker painted last.
    on: Option<(usize, usize)>,
}

/// Reads presses and moves from the one queue that keeps them in order, so a
/// quick stroke within a single frame still paints everything it crossed.
pub fn paint(
    mut events: MessageReader<WindowEvent>,
    screen: Res<Screen>,
    panel: Query<(&ComputedNode, &UiGlobalTransform), With<Content>>,
    stickers: Query<(&Sticker, &ComputedNode, &UiGlobalTransform)>,
    mut stroke: Local<Stroke>,
    workspace: Res<Workspace>,
    mut reading: ResMut<Reading>,
    mut actions: MessageWriter<Action>,
) {
    let mut paint = |action| {
        actions.write(Action::MyCube(action));
    };
    for event in events.read() {
        match event {
            WindowEvent::CursorMoved(moved) => {
                let from = stroke.at.replace(moved.position).unwrap_or(moved.position);
                let Some((side, mut last)) = stroke.on else { continue };
                for at in path(from, moved.position) {
                    if let Some(index) = sticker_at(at, &panel, &stickers)
                        && index / 9 == side
                        && index != last
                    {
                        paint(Intent::Stroke(index));
                        last = index;
                    }
                }
                stroke.on = Some((side, last));
            }
            WindowEvent::MouseButtonInput(input) if input.button == MouseButton::Left => {
                stroke.on = None;
                if input.state == ButtonState::Released {
                    continue;
                }
                let Some(at) = stroke.at else { continue };
                let page = workspace.in_front(&screen);
                let again = reading.repeats(at, page);
                // The buttons have seen this press already.
                reading.press(at, page);
                if !again
                    && !screen.about
                    && let Some(index) = sticker_at(at, &panel, &stickers)
                {
                    paint(Intent::Cell(index));
                    stroke.on = Some((index / 9, index));
                }
            }
            WindowEvent::WindowFocused(focus) if !focus.focused => stroke.on = None,
            _ => {}
        }
    }
}

/// Close enough together not to jump over the corner of a sticker.
fn path(from: Vec2, to: Vec2) -> impl Iterator<Item = Vec2> {
    let steps = (from.distance(to) / 3.0).ceil().clamp(1.0, 4000.0) as u32;
    (1..=steps).map(move |step| from.lerp(to, step as f32 / steps as f32))
}

fn bounds((node, transform): (&ComputedNode, &UiGlobalTransform)) -> Rect {
    let scale = node.inverse_scale_factor();
    Rect::from_center_size(transform.translation * scale, node.size() * scale)
}

fn sticker_at(
    at: Vec2,
    panel: &Query<(&ComputedNode, &UiGlobalTransform), With<Content>>,
    stickers: &Query<(&Sticker, &ComputedNode, &UiGlobalTransform)>,
) -> Option<usize> {
    // Scrolled away means covered by the tabs or the footer.
    if !panel.iter().any(|panel| bounds(panel).contains(at)) {
        return None;
    }
    stickers
        .iter()
        .find(|(_, node, transform)| bounds((node, transform)).contains(at))
        .map(|(sticker, ..)| sticker.0)
}

/// Scrolls until the button in focus is in sight. Only when the focus moves:
/// every change on the page draws the same button again.
pub fn reveal_focus(
    focused: Query<(&Action, &ComputedNode, &UiGlobalTransform), With<Focused>>,
    mut last: Local<Option<Action>>,
    mut content: Query<(&ComputedNode, &UiGlobalTransform, &mut ScrollPosition), With<Content>>,
    mut redraw: MessageWriter<RequestRedraw>,
) {
    const MARGIN: f32 = 8.0;
    let action = focused.single().ok().map(|(action, ..)| *action);
    if std::mem::replace(&mut *last, action) == action {
        return;
    }
    let Ok((_, button, place)) = focused.single() else { return };
    let Ok((node, transform, mut scroll)) = content.single_mut() else { return };
    let (button, view) = (bounds((button, place)), bounds((node, transform)));
    let hidden = ((node.content_size().y - node.size().y) * node.inverse_scale_factor()).max(0.0);
    let above = button.min.y - MARGIN - view.min.y;
    let below = button.max.y + MARGIN - view.max.y;
    let by = if above < 0.0 { above } else { below.max(0.0) };
    let next = (scroll.y + by).clamp(0.0, hidden);
    if (next - scroll.y).abs() > 0.5 {
        scroll.y = next;
        // This frame's layout is done. The next one is not due before an event.
        redraw.write(RequestRedraw);
    }
}

/// Stickers for tests without a window, where a layout could put them.
#[cfg(test)]
pub mod stand_in {
    use super::*;

    pub fn centre(place: usize) -> Vec2 {
        Vec2::new((place % 3) as f32, (place / 3) as f32) * 52.0 + Vec2::new(950.0, 200.0)
    }

    fn node(centre: Vec2, size: Vec2) -> impl Bundle {
        // Physical pixels at 2×, as on most displays.
        let computed =
            ComputedNode { size: 2.0 * size, inverse_scale_factor: 0.5, ..ComputedNode::DEFAULT };
        (computed, UiGlobalTransform::from_translation(2.0 * centre))
    }

    pub fn panel() -> impl Bundle {
        (Content, node(Vec2::new(1000.0, 400.0), Vec2::new(392.0, 700.0)))
    }

    pub fn sticker(index: usize) -> impl Bundle {
        (Sticker(index), node(centre(index % 9), Vec2::splat(46.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fast_stroke_leaves_no_sticker_out() {
        let boxes: Vec<_> = (0..9)
            .map(|i| {
                let corner = Vec2::new((i % 3) as f32, (i / 3) as f32) * 52.0;
                Rect::from_corners(corner, corner + 46.0)
            })
            .collect();
        let mut crossed: Vec<usize> = path(Vec2::splat(5.0), Vec2::new(149.0, 149.0))
            .filter_map(|at| boxes.iter().position(|cell| cell.contains(at)))
            .collect();
        crossed.dedup();
        assert_eq!(crossed, [0, 4, 8]);
        assert_eq!(path(Vec2::ONE, Vec2::ONE).count(), 1);
    }
}
