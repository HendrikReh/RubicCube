//! High scores, settings and tutorial progress, kept in
//! `~/Library/Application Support/RubicCube/save.json`.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// In the user's home folder.
pub const FOLDER: &str = "Library/Application Support/RubicCube";

const BOARD_SIZE: usize = 10;
/// Enough for an average of 12 and some history.
const RECENT_SIZE: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Solver {
    Human,
    /// The two-phase solver.
    Shortest,
    /// The layer-by-layer method.
    LayerByLayer,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub seconds: f32,
    pub moves: u32,
    pub solver: Solver,
    /// Seconds since 1970.
    pub at: u64,
}

/// Results for one kind of starting position.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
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
#[serde(default)]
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

#[derive(Resource, Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Save {
    pub settings: Settings,
    /// Tutorial chapters finished so far.
    pub chapters: usize,
    /// Keyed by the id of the starting position.
    pub boards: BTreeMap<String, Board>,
    #[serde(skip)]
    path: Option<PathBuf>,
}

impl Save {
    /// Keeps malformed data under another name. If reading or moving the file
    /// fails, leave the save without a destination so later writes are disabled.
    pub fn load() -> Save {
        match std::env::home_dir() {
            Some(home) => Save::load_from(&home.join(FOLDER).join("save.json")),
            None => Save::default(),
        }
    }

    pub fn load_from(path: &Path) -> Save {
        let mut save = match std::fs::read(path) {
            Ok(bytes) => match serde_json::from_slice(&bytes) {
                Ok(save) => save,
                Err(error) => {
                    let aside = path.with_extension("unreadable.json");
                    warn!("{}: {error}; keeping it as {}", path.display(), aside.display());
                    // A plain rename could replace an earlier recovery copy.
                    let moved =
                        std::fs::hard_link(path, &aside).and_then(|()| std::fs::remove_file(path));
                    if let Err(error) = moved {
                        error!("could not move it: {error}. Saving is disabled");
                        return Save::default();
                    }
                    Save::default()
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Save::default(),
            Err(error) => {
                error!("could not read {}: {error}. Saving is disabled", path.display());
                return Save::default();
            }
        };
        save.path = Some(path.to_owned());
        save
    }

    pub fn store(&self) {
        let Some(path) = &self.path else { return };
        if let Err(error) = self.write(path) {
            error!("could not save to {}: {error}", path.display());
        }
    }

    /// Writes a new file next to the old one and swaps them, so that a crash
    /// never leaves half a file.
    fn write(&self, path: &Path) -> std::io::Result<()> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let new = path.with_extension("json.new");
        std::fs::write(&new, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&new, path)
    }

    /// Adds a result and returns its place on the board, counted from 1, if it
    /// made it there.
    pub fn record(&mut self, id: &str, entry: Entry) -> Option<usize> {
        let board = self.boards.entry(id.to_owned()).or_default();
        let list = if entry.solver == Solver::Human {
            board.recent.push(entry.seconds);
            let excess = board.recent.len().saturating_sub(RECENT_SIZE);
            board.recent.drain(..excess);
            &mut board.human
        } else {
            &mut board.computer
        };
        let place = list.partition_point(|e| e.seconds <= entry.seconds);
        list.insert(place, entry);
        list.truncate(BOARD_SIZE);
        self.store();
        (place < BOARD_SIZE).then_some(place + 1)
    }

    pub fn board(&self, id: &str) -> Option<&Board> {
        self.boards.get(id)
    }
}

impl Board {
    /// The average used in competitions: of the last `count` solves, drop the
    /// best and the worst and take the mean of the rest.
    pub fn average_of(&self, count: usize) -> Option<f32> {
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
    let hundredths = (seconds as f64 * 100.0 + 1e-3) as u64;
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
    let time = at as libc::time_t;
    // SAFETY: both pointers are valid for the call, and all-zero is a valid `tm`.
    let local = unsafe {
        let mut local: libc::tm = std::mem::zeroed();
        libc::localtime_r(&time, &mut local);
        local
    };
    let month = MONTHS[local.tm_mon.clamp(0, 11) as usize];
    format!("{} {month} {}", local.tm_mday, local.tm_year + 1900)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(seconds: f32) -> Entry {
        Entry { seconds, moves: 50, solver: Solver::Human, at: 0 }
    }

    #[test]
    fn boards_keep_the_best_ten_in_order() {
        let mut save = Save::default();
        for i in 0..12 {
            save.record("random", entry(30.0 - i as f32));
        }
        let board = save.board("random").unwrap();
        assert_eq!(board.human.len(), 10);
        assert_eq!(board.human[0].seconds, 19.0);
        assert!(board.human.is_sorted_by(|a, b| a.seconds <= b.seconds));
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

    fn with_save_file(test: impl FnOnce(&Path)) {
        let folder = std::env::temp_dir().join(format!("rubiccube-test-{}", fastrand::u64(..)));
        std::fs::create_dir(&folder).unwrap();
        test(&folder.join("save.json"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn failed_recovery_preserves_the_original_on_store() {
        with_save_file(|path| {
            std::fs::write(path, b"{ damaged").unwrap();
            std::fs::create_dir(path.with_extension("unreadable.json")).unwrap();

            let save = Save::load_from(path);
            save.store();
            assert_eq!(std::fs::read(path).unwrap(), b"{ damaged");
        });
    }

    #[test]
    fn read_error_disables_saving_even_if_the_path_becomes_writable() {
        with_save_file(|path| {
            // A directory gives a deterministic read error, even when running as root.
            std::fs::create_dir(path).unwrap();
            let save = Save::load_from(path);
            std::fs::remove_dir(path).unwrap();
            std::fs::write(path, b"{\"chapters\":3}").unwrap();

            save.store();
            assert_eq!(Save::load_from(path).chapters, 3);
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
            assert_eq!(std::fs::read(path).unwrap(), b"{ second");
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
            assert_eq!(again.boards["random"].human, save.boards["random"].human);

            std::fs::write(path, b"{ not json").unwrap();
            let mut recovered = Save::load_from(path);
            assert!(recovered.boards.is_empty());
            recovered.record("random", entry(14.0));
            assert_eq!(Save::load_from(path).boards["random"].human, [entry(14.0)]);
            assert_eq!(
                std::fs::read(path.with_extension("unreadable.json")).unwrap(),
                b"{ not json"
            );
        });
    }
}
