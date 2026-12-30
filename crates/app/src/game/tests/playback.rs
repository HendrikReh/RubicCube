use super::*;

fn demo() -> Session {
    let mut session = Session::new();
    session.act(Action::Demo { sequence: "R U", yellow_up: false });
    assert!(session.get::<Puzzle>().active().is_some());
    assert_eq!(session.get::<Playback>().turns_done(), 0);
    session
}

#[test]
fn pause_and_reverse_wait_for_the_layers_to_rest() {
    let mut session = demo();
    session.act(Action::PlayPause);
    assert_eq!(session.get::<Playback>().shown(), (0, 0));
    session.settle();
    assert_eq!(session.get::<Game>().phase(), Phase::Demo { paused: true });
    assert_eq!(session.get::<Playback>().shown(), (0, 1));
    assert_eq!(session.get::<Game>().session.moves(), 1);
    session.act(Action::Back);
    assert!(session.get::<Playback>().reversing());
    assert_eq!(session.get::<Playback>().turns_done(), 1);
    session.settle();
    assert_eq!(session.get::<Game>().session.moves(), 0);
    assert_eq!(session.get::<Playback>().turns_done(), 0);
    session.act(Action::PlayPause);
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert!(session.get::<Playback>().is_finished());
    assert_eq!(session.get::<Game>().phase(), Phase::Idle);
    assert!(session.get::<Save>().boards.is_empty());
}

#[test]
fn stop_during_demo_settles_only_the_current_motion_and_unlocks() {
    let mut session = demo();
    let mut expected = session.get::<Puzzle>().cube.clone();
    expected.apply("R".parse().unwrap());
    session.act(Action::Stop);
    let stopped = session.get::<Game>().session.position();
    session.settle();
    assert_eq!(session.get::<Game>().session.position(), stopped);
    assert_eq!(session.get::<Puzzle>().cube, expected);
    assert!(!session.get::<Playback>().is_loaded());
    assert_eq!(session.get::<Game>().phase(), Phase::Idle);
    assert!(session.get::<Game>().accepts_turns(session.get::<Coach>()));
    assert!(session.get::<Save>().boards.is_empty());
}

#[test]
fn duplicate_completion_does_not_consume_the_following_motion() {
    let mut session = demo();
    let id = session.get::<Puzzle>().active_id().unwrap();
    session.frame(1000);
    session.frame(16);
    let position = session.get::<Game>().session.position();
    session.0.world_mut().write_message(TurnFinished {
        id,
        turn: "R".parse().unwrap(),
        by: By::Computer,
    });
    session.frame(16);
    assert_eq!(session.get::<Game>().session.position(), position);
    assert_eq!(session.get::<Playback>().turns_done(), 1);
    session.settle();
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert_eq!(session.get::<Playback>().turns_done(), 2);
}

#[test]
fn begin_and_finish_can_arrive_in_the_same_frame() {
    let mut session = Session::new();
    session.send(Action::Demo { sequence: "R U", yellow_up: false });
    session.frame(1000);
    assert_eq!(session.get::<Playback>().turns_done(), 1);
    assert_eq!(session.get::<Game>().session.moves(), 1);
    session.frame(1000);
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert_eq!(session.get::<Playback>().turns_done(), 2);
    assert_eq!(session.get::<Game>().phase(), Phase::Idle);
}

#[test]
fn the_explanation_and_focus_follow_the_same_motion_in_both_directions() {
    let mut session = Session::new();
    let first = [1, 1, 1];
    let second = [-1, -1, -1];
    let step = |name: &str, cell| method::Step {
        stage: Stage::WhiteCorners,
        text: name.into(),
        focus: vec![cell],
        turns: parse_sequence(name).unwrap(),
    };
    let world = session.0.world_mut();
    world.resource_mut::<Game>().session.demo();
    world.resource_mut::<Puzzle>().reset(Cube::from_sequence(&parse_sequence("U' R'").unwrap()));
    world.resource_mut::<Playback>().load_plan(vec![step("R", first), step("U", second)]);

    let check = |session: &Session, name, cell, other| {
        assert_eq!(session.get::<Playback>().current().unwrap().group.text, name);
        let focus = session.get::<scene::Highlight>().0.as_ref().unwrap();
        assert!(focus.contains(&cell));
        assert!(!focus.contains(&other));
    };
    session.frame(16);
    check(&session, "R", first, second);
    session.act(Action::PlayPause);
    check(&session, "R", first, second);
    session.settle();
    check(&session, "U", second, first);
    session.act(Action::Back);
    check(&session, "R", first, second);
    session.settle();
    check(&session, "R", first, second);
}

fn slow_solution() -> Session {
    let mut session = Session::new();
    session
        .0
        .add_systems(Startup, (ui::spawn_panel, ui::spawn_hud))
        .add_systems(PostUpdate, (ui::rebuild, ui::update_strip));
    session.turns("D");
    session.settle();
    session.send(Action::Speed(Speed::Slow));
    session.act(Action::Solve(Method::LayerByLayer));
    session.run_jobs();
    session.frame(16);
    session
}

#[test]
fn an_explained_solution_keeps_its_face_names_while_paused() {
    use crate::view::View;
    let mut session = slow_solution();
    session.act(Action::PlayPause);
    session.0.world_mut().resource_mut::<View>().look(View::LEFT);
    session.settle();
    assert_eq!(session.get::<Game>().phase(), Phase::Paused(Method::LayerByLayer));
    assert_eq!(session.get::<Puzzle>().cube, Cube::from_sequence(&parse_sequence("D z2").unwrap()));
    assert_eq!(session.get::<View>().home, Some(View::RIGHT));
    session.act(Action::Stop);
    assert_eq!(session.get::<View>().home, None);
}

#[test]
fn slow_playback_keeps_the_panel_chip_and_focus_on_the_moving_group() {
    let mut session = slow_solution();
    // Turning D once leads to a two-step plan. The first step turns the
    // whole cube over. The second matches the yellow edges to the centres.
    let groups = session.get::<Playback>().groups().to_vec();
    let [first, last] = &groups[..] else { panic!("expected two steps") };
    assert!(first.turns[0].is_whole_cube());
    assert_eq!(last.turns, parse_sequence("U'").unwrap());
    assert_ne!(first.focus, last.focus);

    let check = |session: &mut Session, group: &gameplay::Group, turn: Turn| {
        let moving = session.get::<Puzzle>().active().unwrap();
        assert_eq!((moving.axis, moving.layers), (turn.axis(), turn.layers()));
        assert_eq!(moving.angle.signum(), (turn.quarters() as f32).signum());
        let mut focus = scene::Highlight::default();
        focus.show_step(&group.focus);
        assert_eq!(session.get::<scene::Highlight>().0, focus.0);
        let world = session.0.world_mut();
        let mut yellow = Vec::new();
        let mut labels = Vec::new();
        for (text, parent) in world.query::<(&Text, &ChildOf)>().iter(world) {
            labels.push(text.0.as_str());
            let chip = world.entity(parent.parent());
            if chip.get::<ChildOf>().is_some_and(|p| world.get::<ui::Chips>(p.parent()).is_some())
                && chip.get::<BackgroundColor>().unwrap().0 == crate::theme::ACCENT
            {
                yellow.push(text.0.as_str());
            }
        }
        assert_eq!(yellow, [turn.to_string()]);
        assert!(labels.iter().any(|label| label.starts_with("1 turn, found in ")));
        assert!(
            labels.iter().any(|label| label.starts_with("Step ") && label.ends_with("/1 done"))
        );
        assert!(labels.contains(&group.heading.as_str()));
        assert!(labels.contains(&group.text.as_str()));
    };
    session.act(Action::PlayPause);
    session.frame(1000);
    check(&mut session, first, first.turns[0]);
    session.settle();
    session.act(Action::Back);
    check(&mut session, first, first.turns[0].inverse());
    session.settle();
    session.act(Action::Forward);
    check(&mut session, first, first.turns[0]);
    session.settle();
    session.act(Action::Forward);
    session.frame(550);
    check(&mut session, last, last.turns[0]);
    session.settle();
    assert!(matches!(session.get::<Game>().phase(), Phase::Done(_)));
    assert!(session.get::<scene::Highlight>().0.is_none());
    session.act(Action::Back);
    check(&mut session, last, last.turns[0].inverse());
}
