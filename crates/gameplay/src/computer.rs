//! Exact intervals and speed classification for a computer solve.

use std::time::Duration;

/// Mixed attempts belong outside every fixed-speed comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PaceClass {
    Slow,
    Normal,
    Fast,
    Mixed,
}

/// Two consecutive intervals on the same clock as the completed attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComputerTimes {
    pub speed: PaceClass,
    pub search: Duration,
    pub playback: Duration,
}

/// Accumulate classification changes and remember the one boundary between
/// search and playback. The session remains the only source of elapsed time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComputerClock {
    speed: PaceClass,
    search: Option<Duration>,
}

impl ComputerClock {
    pub fn new(speed: PaceClass) -> Self {
        Self { speed, search: None }
    }

    /// Observe each setting choice from request to completion, including
    /// changes that happen in the same frame or while waiting for the worker.
    pub fn speed_changed(&mut self, speed: PaceClass) {
        if self.speed != speed {
            self.speed = PaceClass::Mixed;
        }
    }

    /// Capture elapsed time when the validated solution becomes playable.
    pub fn published(&mut self, elapsed: Duration) {
        self.search.get_or_insert(elapsed);
    }

    pub fn times(&self, result: crate::Completion) -> Option<ComputerTimes> {
        result.method?;
        let search = self.search?;
        let playback = result.elapsed.checked_sub(search)?;
        Some(ComputerTimes { speed: self.speed, search, playback })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Completion, Method};

    #[test]
    fn only_a_published_computer_solution_with_ordered_timestamps_has_a_split() {
        let mut clock = ComputerClock::new(PaceClass::Fast);
        let mut result = Completion {
            board: None,
            method: Some(Method::Shortest),
            elapsed: Duration::from_nanos(12),
            moves: 1,
        };
        assert_eq!(clock.times(result), None);
        clock.published(Duration::from_nanos(13));
        assert_eq!(clock.times(result), None);
        clock.published(Duration::from_nanos(16));
        result.elapsed = Duration::from_nanos(17);
        assert_eq!(clock.times(result).unwrap().playback, Duration::from_nanos(4));
        result.method = None;
        assert_eq!(clock.times(result), None);
    }
}
