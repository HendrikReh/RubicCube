use cube::method::Stage;
use gameplay::lessons::{Block, CHAPTERS, Goal, StepId, TOPICS, TopicId};
use gameplay::{ChapterId, Command, Controls, Event, Session, Setup};
use std::collections::HashSet;
use std::time::Duration;

#[test]
fn stage_lessons_prepare_their_own_position_even_when_chosen_out_of_order() {
    let mut session = Session::default();
    for stage in Stage::ALL.into_iter().rev() {
        let id = ChapterId::for_stage(stage);
        let setup = Setup::Practice { stage, only: false };
        let effect = session.dispatch(Command::Lesson(id), &Controls::default(), Duration::ZERO);
        assert_eq!(effect, Ok(Event::Prepare(setup)));
        assert_eq!(session.setup(), setup);
    }
}

#[test]
fn reordered_chapters_and_tasks_keep_their_keys_and_own_content() {
    let mut order = ChapterId::ALL;
    order.reverse();
    let mut keys = HashSet::new();
    for id in order {
        assert!(keys.insert(id.key()));
        assert_eq!(ChapterId::parse(id.key()), Some(id));
        if let Some(stage) = id.stage() {
            assert_eq!(id, ChapterId::for_stage(stage));
            assert_eq!(id.title(), stage.title());
            assert!(id.lesson().is_none());
        } else {
            let lesson = id.lesson().unwrap();
            assert_eq!(lesson.id, id);
            assert_eq!(lesson.title, id.title());
            assert!(!lesson.tasks.is_empty());
            for task in lesson.tasks.iter().rev() {
                let restored = StepId::parse(task.id.key()).unwrap();
                assert_eq!(lesson.task(restored).unwrap().text, task.text);
            }
        }
    }
    assert_eq!(ChapterId::FirstSequence.key(), "first-sequence");
    assert_eq!(order.len(), 10);
    assert_eq!(CHAPTERS.len(), 3);
    let first = ChapterId::FirstSequence.lesson().unwrap();
    let step = StepId::parse("first-trigger").unwrap();
    assert!(matches!(first.task(step).unwrap().goal, Goal::Turns("R U R' U'")));
    assert!(ChapterId::ReadTheMoves.lesson().unwrap().task(step).is_none());
    assert!(StepId::parse("missing-step").is_none());
}

#[test]
fn topics_link_to_the_right_practice_and_all_instruction_keys_are_unique() {
    let mut topics = HashSet::new();
    let mut steps = HashSet::new();
    for task in CHAPTERS.iter().flat_map(|lesson| lesson.tasks) {
        assert!(steps.insert(task.id.key()));
    }
    let mut practice = HashSet::new();
    for topic in TOPICS.iter().rev() {
        assert!(topics.insert(topic.id.key()));
        assert_eq!(topic.id.topic().title, topic.title);
        for block in topic.blocks {
            match block {
                Block::Demo { id, .. } => {
                    assert!(steps.insert(id.key()));
                    assert_eq!(StepId::parse(id.key()), Some(*id));
                }
                Block::Practice(stage) => {
                    assert_eq!(topic.id, TopicId::Stage(*stage));
                    assert!(topic.yellow_up);
                    assert!(practice.insert(*stage));
                }
                _ => {}
            }
        }
    }
    assert_eq!(topics.len(), 12);
    assert_eq!(steps.len(), 22);
    assert_eq!(practice, HashSet::from(Stage::ALL));
    for (stage, key) in Stage::ALL.into_iter().zip([
        "white-cross",
        "white-corners",
        "middle-edges",
        "yellow-cross",
        "yellow-edges",
        "place-corners",
        "twist-corners",
    ]) {
        assert_eq!(ChapterId::for_stage(stage).key(), key);
        assert_eq!(TopicId::Stage(stage).key(), key);
        assert_eq!(
            TopicId::Stage(stage).topic().title,
            format!("{}. {}", stage.number(), stage.title())
        );
    }
}
