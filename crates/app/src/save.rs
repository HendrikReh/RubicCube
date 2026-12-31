//! High scores, settings and tutorial progress, kept in
//! `~/Library/Application Support/RubicCube/save.json`.

mod codec;
mod storage;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub use crate::platform::FOLDER;

use gameplay::{Completion, ComputerTimes, Scores};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Solver {
    Human,
    /// The two-phase solver.
    Shortest,
    /// The layer-by-layer method.
    LayerByLayer,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub seconds: f32,
    pub moves: u32,
    pub solver: Solver,
    /// Seconds since 1970.
    pub at: u64,
}

/// Results for one kind of starting position.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Board {
    /// Best first.
    pub human: Vec<Entry>,
    pub computer: Vec<Entry>,
    /// Human times in the order they were set, oldest first.
    pub recent: Vec<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Speed {
    Slow,
    Normal,
    Fast,
}

impl Speed {
    pub const ALL: [Speed; 3] = [Speed::Slow, Speed::Normal, Speed::Fast];

    pub fn label(self) -> &'static str {
        match self {
            Speed::Slow => "Slow",
            Speed::Normal => "Normal",
            Speed::Fast => "Fast",
        }
    }

    pub fn seconds_per_turn(self) -> f32 {
        match self {
            Speed::Slow => 0.62,
            Speed::Normal => 0.26,
            Speed::Fast => 0.09,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub sound: bool,
    pub inspection: bool,
    pub speed: Speed,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { sound: true, inspection: false, speed: Speed::Normal }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Damaged,
    Unsupported,
    Unreadable,
    Recovery,
    Locked,
    Changed,
    Write,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Ready,
    ReadOnly(Problem),
    Recovered,
    Restored,
    Failed,
}

#[derive(Resource, Debug, Default)]
pub struct Save {
    pub settings: Settings,
    pub progress: gameplay::Progress,
    /// What older versions displayed, without individual achievements.
    pub earlier_chapters: usize,
    /// Keyed by the id of the starting position.
    pub boards: BTreeMap<String, Scores>,
    /// Schema 2 results did not carry exact duration and method configuration.
    pub previous: BTreeMap<String, Board>,
    /// Unversioned scores never compete with new results.
    pub legacy: BTreeMap<String, Board>,
    pub legacy_chapters: usize,
    writer: Option<storage::Writer>,
    pub status: Status,
    pub unsaved: bool,
}

impl Save {
    /// Keeps malformed data under another name. If reading or moving the file
    /// fails, leave the save without a destination so later writes are disabled.
    #[cfg(not(feature = "script"))]
    pub fn load() -> Save {
        match crate::platform::save_folder() {
            Some(folder) => Save::load_from(&folder.join("save.json")),
            None => Save::read_only(Problem::Unreadable),
        }
    }

    fn read_only(reason: Problem) -> Save {
        Save { status: Status::ReadOnly(reason), ..Save::default() }
    }

    pub fn load_from(path: &Path) -> Save {
        storage::open(path)
    }

    pub fn retry(&mut self) {
        if self.status == Status::Failed {
            self.flush();
        }
    }

    pub fn store(&mut self) {
        self.unsaved = true;
        if self.writer.is_none() || self.status == Status::Failed {
            return;
        }
        self.flush();
    }

    fn flush(&mut self) {
        #[cfg(feature = "profiling")]
        let started = std::time::Instant::now();
        let encoded = codec::encode(self);
        let Some(writer) = &mut self.writer else { return };
        self.status = match encoded.and_then(|bytes| writer.commit(bytes)) {
            Ok(()) => {
                self.unsaved = false;
                Status::Ready
            }
            Err(Problem::Write) => Status::Failed,
            Err(reason) => {
                self.writer = None;
                Status::ReadOnly(reason)
            }
        };
        #[cfg(feature = "profiling")]
        crate::profile::write(started, self.status == Status::Ready);
    }

    /// Only the completion decides which board can receive a score.
    pub fn record_completion(
        &mut self,
        result: Completion,
        timing: Option<ComputerTimes>,
        at: u64,
    ) -> Option<usize> {
        let id = result.board?.key();
        let rank = if let Some(scores) = self.boards.get_mut(id) {
            scores.record(result, timing, at).ok()?
        } else {
            let mut scores = Scores::default();
            let rank = scores.record(result, timing, at).ok()?;
            self.boards.insert(id.to_owned(), scores);
            rank
        };
        self.store();
        rank
    }

    pub fn board(&self, id: &str) -> Option<&Scores> {
        self.boards.get(id)
    }

    #[cfg(test)]
    fn record(&mut self, id: &str, entry: gameplay::Score) -> Option<usize> {
        let result = Completion {
            board: gameplay::BoardId::parse(id),
            elapsed: entry.elapsed,
            moves: entry.moves,
            method: None,
        };
        self.record_completion(result, None, entry.at)
    }
}

impl Board {
    /// The average used in competitions: of the last `count` solves, drop the
    /// best and the worst and take the mean of the rest.
    pub fn average_of(&self, count: usize) -> Option<f32> {
        if !matches!(count, 5 | 12) {
            return None;
        }
        let start = self.recent.len().checked_sub(count)?;
        let mut times = self.recent[start..].to_vec();
        times.sort_by(f32::total_cmp);
        let counted = &times[1..count - 1];
        Some(counted.iter().sum::<f32>() / counted.len() as f32)
    }
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `83.456` as `1:23.45`. Cut off, not rounded, as in competitions.
pub fn format_time(seconds: f32) -> String {
    format_hundredths((seconds as f64 * 100.0 + 1e-3) as u128)
}

/// Live results are still exact. Truncate only once, just as on the HUD.
pub fn format_elapsed(elapsed: std::time::Duration) -> String {
    format_hundredths(elapsed.as_millis() / 10)
}

fn format_hundredths(hundredths: u128) -> String {
    let (minutes, rest) = (hundredths / 6000, hundredths % 6000);
    if minutes > 0 {
        format!("{minutes}:{:02}.{:02}", rest / 100, rest % 100)
    } else {
        format!("{}.{:02}", rest / 100, rest % 100)
    }
}

/// The local date, such as `26 Dec 2026`.
pub fn format_date(at: u64) -> String {
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let Some((day, month, year)) = crate::platform::local_date(at) else {
        return "—".to_owned();
    };
    format!("{day} {} {year}", MONTHS[month])
}

#[cfg(test)]
pub(crate) fn example(data: &[u8]) -> Save {
    codec::decode(data).expect("a valid score fixture")
}

#[cfg(test)]
mod regression;

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn entry(seconds: f32) -> gameplay::Score {
        gameplay::Score { elapsed: std::time::Duration::from_secs_f32(seconds), moves: 50, at: 0 }
    }

    #[test]
    fn unavailable_local_dates_have_a_placeholder() {
        assert_eq!(format_date(u64::MAX), "—");
        assert_eq!(format_date(i64::MAX as u64), "—");
    }

    #[test]
    fn live_hundredths_never_round_up() {
        assert_eq!(format_elapsed(std::time::Duration::from_micros(1_239_999)), "1.23");
        assert_eq!(format_elapsed(std::time::Duration::from_millis(83_450)), "1:23.45");
    }

    #[test]
    fn boards_keep_the_best_ten_in_order() {
        let mut save = Save::default();
        for i in 0..12 {
            save.record("random", entry(30.0 - i as f32));
        }
        let board = save.board("random").unwrap();
        assert_eq!(board.human().len(), 10);
        assert_eq!(board.human()[0], entry(19.0));
        assert!(board.human().is_sorted_by_key(|e| e.elapsed));
        assert_eq!(save.record("random", entry(5.0)), Some(1));
        assert_eq!(save.record("random", entry(5.0)), Some(2), "ties go below");
        assert_eq!(save.record("random", entry(99.0)), None);
        assert_eq!(save.record("superflip", entry(99.0)), Some(1));
    }

    #[test]
    fn averages_drop_best_and_worst() {
        let mut board = Board { recent: vec![100.0, 10.0, 11.0, 12.0, 13.0], ..default() };
        assert_eq!(board.average_of(5), Some(12.0));
        assert_eq!(board.average_of(12), None);
        board.recent.push(1.0);
        assert_eq!(board.average_of(5), Some(11.0), "only the last five count");
    }

    #[test]
    fn times_are_cut_off_not_rounded() {
        assert_eq!(format_time(9.999), "9.99");
        assert_eq!(format_time(83.456), "1:23.45");
        assert_eq!(format_time(0.0), "0.00");
        assert_eq!(format_time(60.0), "1:00.00");
    }

    pub(super) fn with_save_file(test: impl FnOnce(&Path)) {
        let folder = std::env::temp_dir().join(format!("rubiccube-test-{}", fastrand::u64(..)));
        std::fs::create_dir(&folder).unwrap();
        test(&folder.join("save.json"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    fn damaged_bytes(path: &Path) -> Vec<u8> {
        let file = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .flatten()
            .find(|f| f.file_name().to_string_lossy().starts_with("save.json.unreadable-"))
            .unwrap();
        std::fs::read(file.path()).unwrap()
    }

    #[test]
    fn failed_recovery_preserves_the_original_on_store() {
        with_save_file(|path| {
            std::fs::write(path, b"{ damaged").unwrap();
            storage::FAIL.set(Some(storage::Point::Recovery));

            let mut save = Save::load_from(path);
            save.store();
            assert_eq!(std::fs::read(path).unwrap(), b"{ damaged");
        });
    }

    #[test]
    fn read_error_disables_saving_even_if_the_path_becomes_writable() {
        with_save_file(|path| {
            // A directory gives a deterministic read error, even when running as root.
            std::fs::create_dir(path).unwrap();
            let mut save = Save::load_from(path);
            std::fs::remove_dir(path).unwrap();
            std::fs::write(path, b"{\"chapters\":3}").unwrap();

            save.store();
            assert_eq!(Save::load_from(path).earlier_chapters, 3);
        });
    }

    #[test]
    fn recovery_never_replaces_an_earlier_copy() {
        with_save_file(|path| {
            let aside = path.with_extension("unreadable.json");
            std::fs::write(&aside, b"{ first").unwrap();
            std::fs::write(path, b"{ second").unwrap();

            Save::load_from(path).store();
            assert_eq!(std::fs::read(aside).unwrap(), b"{ first");
            assert_eq!(damaged_bytes(path), b"{ second");
        });
    }

    #[test]
    fn save_file_round_trips_and_survives_damage() {
        with_save_file(|path| {
            let mut save = Save::load_from(path);
            save.settings.inspection = true;
            save.record("random", entry(12.5));
            let again = Save::load_from(path);
            assert!(again.settings.inspection);
            assert_eq!(again.boards["random"].human(), save.boards["random"].human());

            drop(again);
            drop(save);
            std::fs::write(path, b"{ not json").unwrap();
            let mut recovered = Save::load_from(path);
            assert!(recovered.boards.is_empty());
            recovered.record("random", entry(14.0));
            assert_eq!(Save::load_from(path).boards["random"].human(), [entry(14.0)]);
            assert_eq!(damaged_bytes(path), b"{ not json");
        });
    }
}
