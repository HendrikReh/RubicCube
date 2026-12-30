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
    assert_eq!(
        session.get::<Coach>().finished(),
        Some(Finished::Chapter(gameplay::ChapterId::HandleTheCube))
    );
    assert_eq!(
        session
            .get::<Save>()
            .progress
            .status(gameplay::Unit::Chapter(gameplay::ChapterId::HandleTheCube)),
        gameplay::Achievement::Independent
    );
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
        assert_eq!(
            session.get::<Coach>().finished(),
            Some(Finished::Chapter(gameplay::ChapterId::HandleTheCube))
        );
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
        assert!(!session.get::<Coach>().showing());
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

#[test]
fn third_chapter_first_leaves_the_first_two_unfinished() {
    let mut session = Session::new();
    let id = gameplay::ChapterId::at(2).unwrap();
    session.act(Action::Chapter(id));
    for _ in 0..2 {
        let turns = session.get::<Coach>().turns().to_vec();
        assert!(!turns.is_empty());
        for turn in turns {
            session.send(Action::Turn(turn));
        }
        session.settle();
    }
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert_eq!(session.get::<Coach>().finished(), Some(Finished::Chapter(id)));
    let progress = session.get::<Save>().progress;
    assert_eq!(progress.status(gameplay::Unit::Chapter(id)), gameplay::Achievement::Independent);
    for other in gameplay::ChapterId::ALL.into_iter().filter(|&other| other != id) {
        assert_eq!(
            progress.status(gameplay::Unit::Chapter(other)),
            gameplay::Achievement::Available
        );
    }
}

#[test]
fn first_batch_and_last_move_do_not_race_the_coach() {
    use gameplay::{Achievement, ChapterId, Unit};
    let mut session = Session::new();
    let id = ChapterId::FirstSequence;
    session.send(Action::Chapter(id));
    session.turns("F");
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert_eq!(session.get::<Coach>().expected(), Some("R".parse().unwrap()));
    for _ in 0..2 {
        let turns = session.get::<Coach>().turns().to_vec();
        for turn in turns {
            session.send(Action::Turn(turn));
        }
        session.send(Action::HintShortcut);
        session.settle();
        assert!(!session.get::<Coach>().showing());
    }
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert_eq!(session.get::<Save>().progress.status(Unit::Chapter(id)), Achievement::Independent);
}

#[test]
fn the_next_task_resumes_after_restarting_the_app() {
    use gameplay::{Achievement, ChapterId, Unit};
    let id = ChapterId::ReadTheMoves;
    let mut session = Session::new();
    session.act(Action::Chapter(id));
    session.act(Action::ShowStep);
    session.settle();
    let progress = session.get::<Save>().progress;
    let mut restored = Session::new();
    restored.0.world_mut().resource_mut::<Save>().progress = progress;
    restored.act(Action::Chapter(id));
    assert_eq!(restored.get::<Puzzle>().cube, Cube::from_sequence(&parse_sequence("R").unwrap()));
    assert_eq!(restored.get::<Coach>().expected(), Some("R'".parse().unwrap()));
    for sequence in ["R'", "U U", "F", "L D'"] {
        restored.turns(sequence);
        restored.settle();
    }
    assert_eq!(restored.get::<Save>().progress.status(Unit::Chapter(id)), Achievement::Assisted);
    for assisted in [false, true] {
        restored.act(Action::Chapter(id));
        for _ in 0..5 {
            if assisted {
                restored.send(Action::ShowStep);
            } else {
                for turn in restored.get::<Coach>().turns().to_vec() {
                    restored.send(Action::Turn(turn));
                }
            }
            restored.settle();
        }
        assert_eq!(
            restored.get::<Save>().progress.status(Unit::Chapter(id)),
            Achievement::Independent
        );
    }
}

#[test]
fn guided_chapters_and_practice_can_start_in_reverse_order() {
    use gameplay::{Achievement, ChapterId, Unit};
    let mut session = Session::new();
    for stage in Stage::ALL.into_iter().rev() {
        let id = ChapterId::for_stage(stage);
        for practice in [true, false] {
            let action = if practice {
                Action::Setup(Setup::Practice { stage, only: true })
            } else {
                Action::Chapter(id)
            };
            session.act(action);
            session.settle();
            assert_eq!(session.get::<Game>().phase(), Phase::Tutorial(id));
            assert_eq!(session.get::<Coach>().stage(), Some(stage));
            let unit = if practice { Unit::Practice(stage) } else { Unit::Chapter(id) };
            assert_eq!(session.get::<Save>().progress.status(unit), Achievement::Started);
            for _ in 0..100 {
                if session.get::<Coach>().finished().is_some() {
                    break;
                }
                assert!(session.get::<Coach>().can_show());
                session.act(Action::ShowStep);
                session.settle();
            }
            let expected = if practice { Finished::Stage(stage) } else { Finished::Cube };
            assert_eq!(session.get::<Coach>().finished(), Some(expected));
            assert_eq!(session.get::<Game>().phase(), Phase::Idle);
            assert!(!session.get::<Coach>().blocks_turns());
            assert_eq!(session.get::<Save>().progress.status(unit), Achievement::Assisted);
            if practice {
                assert_eq!(
                    session.get::<Save>().progress.status(Unit::Chapter(id)),
                    Achievement::Available
                );
            } else {
                assert!(session.get::<Puzzle>().cube.is_solved());
            }
        }
    }
    assert!(session.get::<Save>().boards.is_empty());
}

#[test]
fn every_learn_demo_runs_out_of_order_without_changing_progress() {
    let mut session = Session::new();
    let mut played = 0;
    for topic in gameplay::lessons::TOPICS.iter().rev() {
        for block in topic.blocks.iter().rev() {
            if let gameplay::lessons::Block::Demo { sequence, .. } = block {
                session.act(Action::Demo { sequence, yellow_up: topic.yellow_up });
                session.settle();
                assert!(session.get::<Puzzle>().cube.is_solved());
                assert_eq!(session.get::<Game>().phase(), Phase::Idle);
                played += 1;
            }
        }
    }
    assert_eq!(played, 13);
    assert_eq!(session.get::<Save>().progress, gameplay::Progress::default());
}

#[test]
fn a_finished_card_leaves_play_shortcuts_and_learn_focus_free() {
    use crate::actions::Tab;
    let mut session = Session::new();
    session.act(Action::Chapter(gameplay::ChapterId::HandleTheCube));
    look_around(&mut session);
    session.turns("R");
    session.settle();
    assert!(!session.get::<Coach>().is_active());
    session.act(Action::Tab(Tab::Learn));
    session.act(Action::Pieces(crate::lessons::Pieces::Corners));
    assert_eq!(session.get::<scene::Highlight>().0.as_ref().unwrap().len(), 8);
    session.act(Action::Tab(Tab::Play));
    assert!(session.get::<View>().home.is_none());
    session.act(Action::HintShortcut);
    session.settle();
    assert_eq!(session.get::<Coach>().mode(), Some(crate::coach::Mode::Hint));
}
