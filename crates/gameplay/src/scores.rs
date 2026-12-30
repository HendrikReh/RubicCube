//! Exact, per-board rankings. Storage and display conversions live in the app.
use crate::{Completion, ComputerTimes, Method, PaceClass, Rejected};
use std::time::Duration;

pub const BEST: usize = 10;
pub const RECENT: usize = 1_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Score {
    pub elapsed: Duration,
    pub moves: u32,
    /// Unix seconds for display, never used to break ties or order history.
    pub at: u64,
}

impl Score {
    fn valid(self) -> bool {
        !self.elapsed.is_zero()
            && self.elapsed.as_nanos() <= u128::from(u64::MAX)
            && self.moves > 0
            && self.at <= 253_402_300_799
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComputerScore {
    pub result: Score,
    pub method: Method,
    pub times: ComputerTimes,
}

impl ComputerScore {
    pub fn group(&self) -> (Method, PaceClass) {
        (self.method, self.times.speed)
    }

    fn valid(&self) -> bool {
        self.result.valid()
            && self.times.search.checked_add(self.times.playback) == Some(self.result.elapsed)
    }
}

/// Best times are independent of the rolling history. Computer rows are
/// contiguous by method and pace. Mixed rows are newest first, never ranked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scores {
    human: Vec<Score>,
    recent: Vec<Score>,
    computer: Vec<ComputerScore>,
}

impl Scores {
    pub fn human(&self) -> &[Score] {
        &self.human
    }
    pub fn recent(&self) -> &[Score] {
        &self.recent
    }
    pub fn computer(&self) -> &[ComputerScore] {
        &self.computer
    }

    pub fn restore(
        human: Vec<Score>,
        recent: Vec<Score>,
        computer: Vec<ComputerScore>,
    ) -> Result<Self, Rejected> {
        if recent.len() > RECENT
            || human.len() != BEST.min(recent.len())
            || !human.iter().chain(&recent).copied().all(Score::valid)
            || !human.is_sorted_by_key(|s| s.elapsed)
            || !computer.is_sorted_by_key(ComputerScore::group)
            || !computer.iter().all(ComputerScore::valid)
        {
            return Err(Rejected);
        }
        // With a full rolling window, older bests may precede the recent solves.
        // On exact ties, earlier arrivals keep their places.
        let mut expected = recent.clone();
        expected.sort_by_key(|s| s.elapsed);
        if recent.len() < RECENT {
            if expected[..human.len()] != human {
                return Err(Rejected);
            }
        } else {
            // At the cutoff all ties might be older than the rolling window.
            // Every faster recent row must occur after any older ties.
            let cutoff = human[BEST - 1].elapsed;
            let faster = expected.partition_point(|s| s.elapsed < cutoff);
            for ties in expected[..faster].chunk_by(|a, b| a.elapsed == b.elapsed) {
                let elapsed = ties[0].elapsed;
                let end = human.partition_point(|s| s.elapsed <= elapsed);
                if !human[..end].ends_with(ties) {
                    return Err(Rejected);
                }
            }
        }
        for group in computer.chunk_by(|a, b| a.group() == b.group()) {
            if group.len() > BEST
                || (group[0].times.speed != PaceClass::Mixed
                    && !group.is_sorted_by_key(|s| s.result.elapsed))
            {
                return Err(Rejected);
            }
        }
        Ok(Self { human, recent, computer })
    }

    /// Only a verified completion with its matching timing evidence may enter.
    /// Ok(None) is a valid result outside the ranking or a mixed-speed run.
    pub fn record(
        &mut self,
        completion: Completion,
        times: Option<ComputerTimes>,
        at: u64,
    ) -> Result<Option<usize>, Rejected> {
        let result = Score { elapsed: completion.elapsed, moves: completion.moves, at };
        if completion.board.is_none() || !result.valid() {
            return Err(Rejected);
        }
        match (completion.method, times) {
            (None, None) => {
                if self.recent.len() == RECENT {
                    self.recent.remove(0);
                }
                self.recent.push(result);
                let rank = self.human.partition_point(|s| s.elapsed <= result.elapsed);
                if rank == BEST {
                    return Ok(None);
                }
                self.human.insert(rank, result);
                self.human.truncate(BEST);
                Ok(Some(rank + 1))
            }
            (Some(method), Some(times)) => {
                let score = ComputerScore { result, method, times };
                if !score.valid() {
                    return Err(Rejected);
                }
                let start = self.computer.partition_point(|s| s.group() < score.group());
                let end = self.computer.partition_point(|s| s.group() <= score.group());
                let mixed = times.speed == PaceClass::Mixed;
                let rank = if mixed {
                    0
                } else {
                    self.computer[start..end]
                        .partition_point(|s| s.result.elapsed <= result.elapsed)
                };
                if rank == BEST {
                    return Ok(None);
                }
                self.computer.insert(start + rank, score);
                if end - start == BEST {
                    self.computer.remove(end);
                }
                Ok((!mixed).then_some(rank + 1))
            }
            _ => Err(Rejected),
        }
    }

    /// Drop exactly one fastest and one slowest. Divide only after summing
    /// integer nanoseconds, including when all times are identical.
    pub fn average_of(&self, count: usize) -> Option<Duration> {
        if !matches!(count, 5 | 12) {
            return None;
        }
        let start = self.recent.len().checked_sub(count)?;
        let mut times = self.recent[start..].iter().map(|s| s.elapsed.as_nanos());
        let first = times.next()?;
        let (mut sum, mut min, mut max) = (first, first, first);
        for t in times {
            sum += t;
            min = min.min(t);
            max = max.max(t);
        }
        Some(Duration::from_nanos(((sum - min - max) / (count - 2) as u128) as u64))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BoardId;

    #[test]
    fn full_window_cannot_omit_a_faster_solve_or_reorder_equal_times() {
        let mut scores = Scores::default();
        for n in 1..=RECENT as u64 {
            scores.record(human(n.max(2)), None, n).unwrap();
        }
        let mut missing = scores.human.clone();
        missing[0].elapsed = Duration::from_nanos(1);
        assert!(Scores::restore(missing, scores.recent.clone(), vec![]).is_err());
        let mut swapped = scores.human.clone();
        swapped.swap(0, 1);
        assert!(Scores::restore(swapped, scores.recent.clone(), vec![]).is_err());
        // An older exact tie wins the last place.
        let mut older = scores.human.clone();
        older[9].at = 0;
        assert!(Scores::restore(older, scores.recent, vec![]).is_ok());
    }
    fn human(ns: u64) -> Completion {
        Completion {
            board: Some(BoardId::RANDOM),
            method: None,
            elapsed: Duration::from_nanos(ns),
            moves: 9,
        }
    }

    #[test]
    fn exact_ties_are_stable_and_averages_trim_once() {
        let mut scores = Scores::default();
        for (i, n) in [5, 4, 3, 2, 1, 1, 1, 1, 1, 1, 1, 1].into_iter().enumerate() {
            scores.record(human(1_000_000_000 + n), None, i as u64).unwrap();
            if i == 4 {
                assert_eq!(scores.average_of(5), Some(Duration::from_nanos(1_000_000_003)));
                assert_eq!(scores.average_of(12), None);
            }
        }
        assert_eq!(scores.human()[0].at, 4);
        assert_eq!(scores.human()[1].at, 5);
        assert_eq!(scores.average_of(5), Some(Duration::from_nanos(1_000_000_001)));
        assert_eq!(scores.average_of(12), Some(Duration::from_nanos(1_000_000_001)));
        assert_eq!(scores.average_of(2), None);
    }

    #[test]
    fn only_compatible_runs_compete_and_mixed_is_history_only() {
        let mut scores = Scores::default();
        for method in [Method::Shortest, Method::LayerByLayer] {
            for speed in [PaceClass::Fast, PaceClass::Normal, PaceClass::Slow, PaceClass::Mixed] {
                for i in 1..=12 {
                    let result = Completion { method: Some(method), ..human(i) };
                    let times = ComputerTimes {
                        speed,
                        search: Duration::from_nanos(1),
                        playback: Duration::from_nanos(i - 1),
                    };
                    let rank = scores.record(result, Some(times), i).unwrap();
                    assert_eq!(rank, (speed != PaceClass::Mixed && i <= 10).then_some(i as usize));
                }
            }
        }
        assert!(scores.recent().is_empty());
        assert_eq!(scores.computer().len(), 80);
        for rows in scores.computer().chunks(10) {
            assert_eq!(
                rows[0].result.at,
                if rows[0].times.speed == PaceClass::Mixed { 12 } else { 1 }
            );
        }
    }

    #[test]
    fn unverified_or_inconsistent_results_do_not_mutate_history() {
        let mut scores = Scores::default();
        let times = ComputerTimes {
            speed: PaceClass::Normal,
            search: Duration::ZERO,
            playback: Duration::ZERO,
        };
        for result in [
            Completion { board: None, ..human(2) },
            human(0),
            Completion { method: Some(Method::Shortest), ..human(2) },
        ] {
            assert_eq!(scores.record(result, None, 1), Err(Rejected));
            assert_eq!(scores.record(result, Some(times), 1), Err(Rejected));
        }
        assert_eq!(scores, Scores::default());
    }
}
