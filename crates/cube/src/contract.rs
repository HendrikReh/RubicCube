//! Shared request controls for the search and teaching algorithms.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// One-way cancellation for one request. Give each worker a clone and retain
/// a handle for the caller. A new request needs a fresh token.
#[derive(Clone, Debug, Default)]
pub struct Cancellation(Arc<AtomicBool>);

impl Cancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    pub fn check(&self) -> Result<(), SolveError> {
        if self.is_cancelled() { Err(SolveError::Cancelled) } else { Ok(()) }
    }
}

/// A failed request never returns a partial sequence as a solution.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolveError {
    Cancelled,
    InvalidSolution,
    InvalidPlan,
    Exhausted,
}

impl fmt::Display for SolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Cancelled => "request cancelled",
            Self::InvalidSolution => "solution does not match the requested position",
            Self::InvalidPlan => "invalid teaching plan",
            Self::Exhausted => "no result within the search bounds",
        })
    }
}

impl std::error::Error for SolveError {}
