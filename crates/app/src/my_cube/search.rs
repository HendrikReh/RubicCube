//! Looks for the one way that makes impossible stickers possible: a side that
//! was copied turned round, or a few empty places. Runs beside the interface.

use super::{Id, Workspace};
use acquisition::{Diagnosis, Revision, Snapshot};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use cube::{Cancellation, Face};

/// Enough to turn all six sides every way, and to stop soon after.
const BUDGET: usize = 65_536;

#[derive(Resource, Default)]
pub struct Search(Option<Job>);

struct Job {
    /// Any later edit gets a new revision, which makes this result worthless.
    about: (Id, Revision),
    cancel: Cancellation,
    task: Task<Diagnosis>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

impl Search {
    pub fn is_busy(&self) -> bool {
        self.0.is_some()
    }
}

fn spawn(about: (Id, Revision), stickers: Snapshot, sides: &'static [Face]) -> Job {
    let cancel = Cancellation::default();
    let signal = cancel.clone();
    let work = async move { stickers.diagnose(sides, BUDGET, &signal) };
    let pool = AsyncComputeTaskPool::get();
    #[cfg(not(test))]
    let task = pool.spawn(work);
    // Headless tests tick this executor to control when results arrive.
    #[cfg(test)]
    let task = pool.spawn_local(work);
    Job { about, cancel, task }
}

pub fn run(mut search: ResMut<Search>, mut workspace: ResMut<Workspace>) {
    let Some((id, stickers, sides)) = workspace.wanted() else {
        if search.is_busy() {
            search.0 = None;
        }
        return;
    };
    let about = (id, stickers.revision());
    if search.0.as_ref().is_none_or(|job| job.about != about) {
        search.0 = Some(spawn(about, stickers.clone(), sides));
    }
    let Some(job) = &mut search.0 else { return };
    let Some(result) = block_on(poll_once(&mut job.task)) else { return };
    search.0 = None;
    workspace.found(id, result);
}
