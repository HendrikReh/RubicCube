use super::*;
use crate::save::Speed;
use gameplay::{ComputerTimes, PaceClass};

fn start(method: Method, speed: Speed) -> Session {
    let mut session = Session::new();
    session.act(pattern("tetris"));
    session.settle();
    session.send(Action::Speed(speed));
    session.act(Action::Solve(method));
    assert_eq!(session.get::<Game>().phase(), Phase::Computing(method));
    assert_eq!(session.get::<Game>().computer_times(), None);
    session
}

fn result(session: &Session) -> (Completion, ComputerTimes) {
    let game = session.get::<Game>();
    let Phase::Done(result) = game.phase() else { panic!("solve did not complete") };
    let times = game.computer_times().unwrap();
    assert_eq!(times.search + times.playback, result.elapsed);
    assert!(session.get::<Puzzle>().cube.is_solved());
    assert_eq!(result.moves as usize, session.get::<Playback>().turns_total());
    (result, times)
}

#[test]
fn both_solvers_measure_exact_intervals_at_each_speed() {
    for method in [Method::Shortest, Method::LayerByLayer] {
        for (speed, class) in [
            (Speed::Slow, PaceClass::Slow),
            (Speed::Normal, PaceClass::Normal),
            (Speed::Fast, PaceClass::Fast),
        ] {
            let mut session = start(method, speed);
            let accepted = session.get::<Time<Real>>().elapsed();
            session.frame(25);
            session.run_jobs();
            session.frame(14);
            let published = session.get::<Time<Real>>().elapsed();
            assert_eq!(session.get::<Game>().phase(), Phase::Playing(method));
            assert_eq!(session.get::<Game>().computer_times(), None);
            session.act(Action::Speed(speed));
            session.settle();
            let settled = session.get::<Time<Real>>().elapsed();
            let (completion, times) = result(&session);
            assert!(completion.board.is_some());
            assert_eq!(completion.method, Some(method));
            assert_eq!(completion.elapsed, settled - accepted);
            assert_eq!(
                times,
                ComputerTimes {
                    speed: class,
                    search: Duration::from_millis(39),
                    playback: settled - published,
                }
            );
            assert!(times.playback > Duration::ZERO);
            let rows = session.get::<Save>().boards["tetris"].computer();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].method, method);
            assert_eq!(rows[0].times, times);
            assert_eq!(rows[0].result.moves, completion.moves);
            assert_eq!(rows[0].result.elapsed, completion.elapsed);
        }
    }
}

#[test]
fn changing_back_in_the_same_frame_still_marks_the_run_mixed() {
    for during_search in [true, false] {
        let mut session = start(Method::LayerByLayer, Speed::Fast);
        if !during_search {
            session.run_jobs();
            session.frame(16);
        }
        session.send(Action::Speed(Speed::Slow));
        session.act(Action::Speed(Speed::Fast));
        session.settle();
        let (_, times) = result(&session);
        assert_eq!(times.speed, PaceClass::Mixed);
        assert_eq!(session.get::<Save>().boards["tetris"].computer()[0].times, times);
        assert_eq!(session.get::<Game>().place, None);
        session.act(Action::Speed(Speed::Normal));
        assert_eq!(session.get::<Game>().computer_times(), Some(times));
        session.act(Action::Reset);
        assert_eq!(session.get::<Game>().computer_times(), None);
    }
}

#[test]
fn pausing_excludes_reading_time_and_never_qualifies() {
    let mut session = start(Method::LayerByLayer, Speed::Normal);
    let accepted = session.get::<Time<Real>>().elapsed();
    session.run_jobs();
    session.frame(16);
    session.act(Action::PlayPause);
    session.frame(2500);
    session.act(Action::PlayPause);
    session.settle();
    let (completion, times) = result(&session);
    assert_eq!(completion.board, None);
    assert_eq!(times.search, Duration::from_millis(16));
    let wall = session.get::<Time<Real>>().elapsed() - accepted;
    assert_eq!(wall - completion.elapsed, Duration::from_millis(2516));
    assert!(session.get::<Save>().boards.is_empty());
}

#[test]
fn publication_and_settlement_in_one_frame_do_not_double_count_the_interval() {
    let mut session = Session::new();
    session.turns("R");
    session.settle();
    session.send(Action::Speed(Speed::Fast));
    session.act(Action::Solve(Method::Shortest));
    // Inject a worker time independent of the game's controlled clock.
    solving::inject(
        &mut session,
        Ok(Found::Turns(parse_sequence("R'").unwrap(), Duration::from_secs(2))),
    );
    session.run_jobs();
    session.frame(150);
    let (completion, times) = result(&session);
    assert_eq!(completion.elapsed, Duration::from_millis(150));
    assert_eq!(times.search, completion.elapsed);
    assert_eq!(times.playback, Duration::ZERO);
    assert_eq!(completion.board, None);
    assert_eq!(session.get::<Game>().thinking, Some(Duration::from_secs(2)));
}

#[test]
fn help_before_handover_keeps_the_split_but_denies_a_score() {
    for method in [Method::Shortest, Method::LayerByLayer] {
        let mut session = Session::new();
        session.act(pattern("tetris"));
        session.settle();
        session.act(Action::Hint);
        session.settle();
        session.act(Action::Stop);
        session.act(Action::Solve(method));
        session.settle();
        let (completion, times) = result(&session);
        assert!(session.get::<Game>().session.denied(gameplay::Reason::Hint));
        assert_eq!(completion.board, None);
        assert_eq!(session.get::<Game>().outcome(completion).computer, Some(times));
        assert!(session.get::<Save>().boards.is_empty());
    }
}
