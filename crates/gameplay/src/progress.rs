//! Personal achievements keyed separately for tutorial and practice.
use crate::{ChapterId, lessons::StepId};
use cube::method::Stage;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unit {
    Chapter(ChapterId),
    Practice(Stage),
}

impl Unit {
    pub fn all() -> impl Iterator<Item = Self> {
        ChapterId::ALL
            .into_iter()
            .map(Self::Chapter)
            .chain(Stage::ALL.into_iter().map(Self::Practice))
    }
}

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
pub enum Achievement {
    #[default]
    Available,
    /// A guided stage starts again with a fresh practice position.
    Started,
    /// A scripted lesson resumes at the start of this task.
    Task {
        step: StepId,
        assisted: bool,
    },
    Assisted,
    Independent,
}

impl Achievement {
    pub fn complete(self) -> bool {
        matches!(self, Self::Independent | Self::Assisted)
    }

    pub fn fits(self, unit: Unit) -> bool {
        let lesson = match unit {
            Unit::Chapter(id) => id.lesson(),
            Unit::Practice(_) => None,
        };
        match self {
            Self::Task { step, .. } => lesson.is_some_and(|l| l.task(step).is_some()),
            Self::Started => lesson.is_none(),
            _ => true,
        }
    }
}

/// In-memory slots only. Save files always identify the unit by key.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Progress {
    chapters: [Achievement; ChapterId::COUNT],
    practice: [Achievement; Stage::ALL.len()],
}

impl Progress {
    pub fn status(&self, unit: Unit) -> Achievement {
        match unit {
            Unit::Chapter(id) => self.chapters[id.index()],
            Unit::Practice(stage) => self.practice[stage.number() - 1],
        }
    }

    /// Keep the strongest result. Revisiting a chapter cannot erase a completion.
    pub fn record(&mut self, unit: Unit, value: Achievement) -> bool {
        if !value.fits(unit) || value == Achievement::Available {
            return false;
        }
        let current = match unit {
            Unit::Chapter(id) => &mut self.chapters[id.index()],
            Unit::Practice(stage) => &mut self.practice[stage.number() - 1],
        };
        if *current == value || current.complete() && value != Achievement::Independent {
            return false;
        }
        *current = value;
        true
    }

    pub fn next_chapter(&self) -> Option<ChapterId> {
        ChapterId::ALL
            .into_iter()
            .filter(|&id| !self.status(Unit::Chapter(id)).complete())
            .min_by_key(|&id| self.status(Unit::Chapter(id)) == Achievement::Available)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Achievement::{Assisted, Available, Independent, Started};

    #[test]
    fn reordered_chapters_and_practice_have_separate_records() {
        let mut progress = Progress::default();
        let mut order = ChapterId::ALL;
        order.reverse();
        let first = Unit::Chapter(order[0]);
        let practice = Unit::Practice(order[0].stage().unwrap());
        assert!(progress.record(first, Independent));
        assert_eq!(progress.status(practice), Available);
        assert!(progress.record(practice, Started));
        assert_eq!(progress.status(first), Independent);
        assert_eq!(progress.status(Unit::Chapter(ChapterId::ALL[0])), Available);
        assert!(!progress.record(first, Assisted));
        assert!(!progress.record(first, Started));
        assert!(progress.record(practice, Assisted));
        assert!(progress.record(practice, Independent));
        assert_eq!(progress.status(practice), Independent);
    }

    #[test]
    fn continue_prefers_a_started_chapter_over_unseen_chapters() {
        let mut progress = Progress::default();
        let id = ChapterId::FirstSequence;
        let unit = Unit::Chapter(id);
        let step = id.lesson().unwrap().tasks[1].id;
        assert!(progress.record(unit, Achievement::Task { step, assisted: true }));
        assert_eq!(progress.next_chapter(), Some(id));
        assert!(progress.record(unit, Assisted));
        assert_eq!(progress.next_chapter(), Some(ChapterId::HandleTheCube));
        for id in ChapterId::ALL {
            progress.record(Unit::Chapter(id), Independent);
        }
        assert_eq!(progress.next_chapter(), None);
    }
}
