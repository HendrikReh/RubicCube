use super::*;
use crate::{coach::Finished, view::View};

fn look_around(session: &mut Session) {
    session.0.world_mut().resource_mut::<View>().travelled += 2.0;
    session.frame(16);
}

fn finish_with_queued_turns(frames: &[u64]) {
    let mut session = Session::new();
    session.act(Action::Chapter(gameplay::ChapterId::at(0).expect("known chapter")));
    look_around(&mut session);
    let mut sounds = session.get::<Messages<Sound>>().get_cursor_current();
    session.turns("R U");
    for &millis in frames {
        session.frame(millis);
    }
    let steps = sounds.read(session.get::<Messages<Sound>>()).filter(|s| **s == Sound::Step);
    assert_eq!(steps.count(), 1);
    assert_eq!(session.get::<Coach>().finished, Some(Finished::Chapter(0)));
    assert_eq!(session.get::<Save>().chapters, 1);
    session.turns("F");
    session.settle();
    assert_eq!(
        session.get::<Puzzle>().cube,
        Cube::from_sequence(&parse_sequence("R U F").unwrap())
    );
}

#[test]
fn queued_turns_across_frames_complete_the_chapter_once() {
    finish_with_queued_turns(&[64, 128]);
}

#[test]
fn queued_turns_in_one_frame_complete_the_chapter_once() {
    finish_with_queued_turns(&[192]);
}

#[test]
fn hint_keeps_the_first_chapter_playable() {
    for action in [Action::HintShortcut, Action::ShowStep] {
        let mut session = Session::new();
        session.act(Action::Chapter(gameplay::ChapterId::at(0).expect("known chapter")));
        look_around(&mut session);
        session.act(action);
        for _ in 0..20 {
            session.frame(16);
        }
        assert!(session.get::<Game>().accepts_turns(session.get::<Coach>()));
        session.turns("R");
        session.settle();
        assert_eq!(session.get::<Coach>().finished, Some(Finished::Chapter(0)));
        session.act(action);
        assert!(session.get::<Game>().accepts_turns(session.get::<Coach>()));
    }
}

#[test]
fn demonstrations_require_a_turn_to_show() {
    for action in [Action::ShowStep, Action::HintShortcut] {
        let mut session = Session::new();
        session.act(Action::Chapter(gameplay::ChapterId::at(0).expect("known chapter")));
        session.act(action);
        assert!(session.get::<Game>().accepts_turns(session.get::<Coach>()), "look around");
        assert!(!session.get::<Coach>().showing);
        session.act(Action::Chapter(gameplay::ChapterId::at(1).expect("known chapter")));
        session.act(action);
        assert!(!session.get::<Game>().accepts_turns(session.get::<Coach>()), "demonstrating R");
        session.settle();
        assert_eq!(
            session.get::<Puzzle>().cube,
            Cube::from_sequence(&parse_sequence("R").unwrap())
        );
        assert!(session.get::<Game>().accepts_turns(session.get::<Coach>()));
    }
}
