//! Works out the next steps and short solutions beside the interface.

use super::{Id, Workspace};
use crate::game::{SHORT_SOLUTION_LIMITS, SOLVER};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use cube::{Cancellation, Cube, SolveError, Turn};
use gameplay::physical::{Request, Response, Ticket};

/// What a page is waiting for.
pub enum Wish {
    Lesson(Box<Request>),
    /// Only good for the position and the page it was asked for.
    Short(Ticket, Box<Cube>),
}

pub enum Answer {
    Lesson(Response),
    Short(Result<Vec<Turn>, SolveError>),
}

impl Wish {
    fn about(&self) -> (bool, Ticket) {
        match self {
            Wish::Lesson(request) => (true, request.ticket()),
            Wish::Short(ticket, _) => (false, *ticket),
        }
    }

    pub fn fulfil(self, cancel: &Cancellation) -> Answer {
        match self {
            Wish::Lesson(request) => Answer::Lesson(request.run()),
            Wish::Short(_, cube) => {
                let solution = SOLVER.solve(&cube, SHORT_SOLUTION_LIMITS, cancel);
                Answer::Short(solution.and_then(|found| {
                    found.validate(&cube)?;
                    Ok(found.turns)
                }))
            }
        }
    }
}

#[derive(Resource, Default)]
pub struct Planner(Option<Job>);

struct Job {
    about: (Id, (bool, Ticket)),
    cancel: Cancellation,
    task: Task<Answer>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

impl Planner {
    pub fn is_busy(&self) -> bool {
        self.0.is_some()
    }
}

fn spawn(about: (Id, (bool, Ticket)), wish: Wish) -> Job {
    let cancel = Cancellation::default();
    let signal = cancel.clone();
    let work = async move { wish.fulfil(&signal) };
    let pool = AsyncComputeTaskPool::get();
    #[cfg(not(test))]
    let task = pool.spawn(work);
    // Headless tests tick this executor to control when results arrive.
    #[cfg(test)]
    let task = pool.spawn_local(work);
    Job { about, cancel, task }
}

pub fn run(mut planner: ResMut<Planner>, mut workspace: ResMut<Workspace>) {
    let Some((id, wish)) = workspace.wish() else {
        if planner.is_busy() {
            planner.0 = None;
        }
        return;
    };
    let about = (id, wish.about());
    if planner.0.as_ref().is_none_or(|job| job.about != about) {
        planner.0 = Some(spawn(about, wish));
    }
    let Some(job) = &mut planner.0 else { return };
    let Some(answer) = block_on(poll_once(&mut job.task)) else { return };
    planner.0 = None;
    workspace.answered(id, answer);
}
