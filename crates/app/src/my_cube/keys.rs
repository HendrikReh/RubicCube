//! What a key means in My Cube. The same letters turn layers in Play, so the
//! two never see each other's keys.

use super::solve::View;
use super::{Intent, Key as Edit, Place, Stage, Workspace, swatch};
use crate::actions::Action;
use bevy::input::keyboard::Key;
use cube::Face;

/// A key press with what was held down at that moment.
pub struct Press<'a> {
    pub key: &'a Key,
    /// What the key writes, where the system says so.
    pub text: Option<&'a str>,
    pub shift: bool,
    pub command: bool,
    /// The key is being held down.
    pub repeat: bool,
}

/// One press can write several characters, so there can be several actions.
pub fn translate(workspace: &Workspace, press: &Press, mut write: impl FnMut(Action)) {
    let writing = workspace.question.is_none()
        && matches!(
            workspace.place,
            Place::Scramble { .. } | Place::Name { .. } | Place::Moved { .. }
        );
    if writing && typed(workspace, press, &mut write) {
        return;
    }
    // Holding a key down must not run through several pages.
    if !press.repeat
        && let Some(action) = command(workspace, press)
    {
        write(action);
    }
}

/// Whether the text field took the key.
fn typed(workspace: &Workspace, press: &Press, write: &mut impl FnMut(Action)) -> bool {
    let mut edit = |key| write(Action::MyCube(Intent::Type(key)));
    let key = match press.key {
        Key::Backspace if press.command => Edit::Clear,
        Key::ArrowLeft if press.command => Edit::Home,
        Key::ArrowRight if press.command => Edit::End,
        Key::Backspace => Edit::Backspace,
        Key::Delete => Edit::Delete,
        Key::ArrowLeft => Edit::Left,
        Key::ArrowRight => Edit::Right,
        Key::Home => Edit::Home,
        Key::End => Edit::End,
        // Held down, it goes on writing. The first press may be for a button.
        Key::Space if press.repeat && workspace.focus.is_none() => Edit::Insert(' '),
        Key::Character(c) if press.command => {
            if c.eq_ignore_ascii_case("v") && !press.repeat {
                write(Action::MyCube(Intent::Paste));
            }
            return true;
        }
        Key::Character(c) => {
            for c in press.text.unwrap_or(c).chars() {
                edit(Edit::Insert(if press.shift { capital(c) } else { c }));
            }
            return true;
        }
        _ => return false,
    };
    edit(key);
    true
}

fn capital(c: char) -> char {
    let mut upper = c.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(one), None) => one,
        _ => c,
    }
}

fn command(workspace: &Workspace, press: &Press) -> Option<Action> {
    let session = workspace.current().filter(|_| workspace.question.is_none());
    let painting = session.filter(|session| matches!(session.stage, Stage::Stickers));
    if let Some(solve) = session.and_then(super::Session::solving) {
        // Both hands are on the cube, so single keys do what comes up most.
        let studying = matches!(solve.view, View::Study(_));
        let intent = match press.key {
            Key::ArrowLeft if studying => Intent::Step { forward: false },
            Key::ArrowRight if studying => Intent::Step { forward: true },
            Key::ArrowLeft if !solve.is_asking() => Intent::Earlier,
            Key::ArrowRight if !solve.is_asking() => Intent::Later,
            Key::Character(c) => match (c.to_lowercase().as_str(), press.command) {
                ("r", false) => Intent::Replay,
                ("h", false) | ("z", true) if !press.shift => Intent::Stuck,
                _ => return None,
            },
            Key::ArrowLeft => Intent::PreviousSide,
            Key::ArrowRight => Intent::NextSide,
            _ => return general(press),
        };
        return Some(Action::MyCube(intent));
    }
    if let Some(action) = general(press) {
        return Some(action);
    }
    if let Place::Introduction { .. } = workspace.place {
        let replay = matches!(press.key, Key::Character(c) if c.eq_ignore_ascii_case("r"));
        return (replay && !press.command).then_some(Action::MyCube(Intent::Replay));
    }
    let intent = match press.key {
        Key::Character(c) if press.command => match (c.to_lowercase().as_str(), press.shift) {
            ("z", false) => Intent::Undo,
            ("z", true) => Intent::Redo,
            _ => return None,
        },
        Key::Character(c) => {
            let session = painting?;
            let letter = c.chars().next()?.to_ascii_uppercase();
            if letter == 'T' {
                Intent::TurnSide { clockwise: if press.shift { 3 } else { 1 } }
            } else {
                let scheme = session.draft.scheme();
                Intent::Write(
                    Face::ALL.into_iter().find(|&face| swatch(scheme, face).letter() == letter)?,
                )
            }
        }
        Key::ArrowLeft | Key::ArrowRight if painting.is_none() || press.shift => {
            if *press.key == Key::ArrowRight { Intent::NextSide } else { Intent::PreviousSide }
        }
        Key::ArrowLeft => Intent::Move { right: -1, down: 0 },
        Key::ArrowRight => Intent::Move { right: 1, down: 0 },
        Key::ArrowUp => Intent::Move { right: 0, down: -1 },
        Key::ArrowDown => Intent::Move { right: 0, down: 1 },
        Key::Backspace | Key::Delete => Intent::Erase,
        _ => return None,
    };
    Some(Action::MyCube(intent))
}

/// The same on every page.
fn general(press: &Press) -> Option<Action> {
    Some(Action::MyCube(match press.key {
        Key::Tab => Intent::Focus { back: press.shift },
        Key::Escape => Intent::Cancel,
        Key::Enter => Intent::Press { space: false },
        Key::Space => Intent::Press { space: true },
        _ => return None,
    }))
}
