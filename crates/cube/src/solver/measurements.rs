//! One fixed-size record per request, including unsuccessful and cancelled searches.
use super::{Search, Shared};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{OnceLock, mpsc::Sender};
use std::time::Duration;

impl<'a> Search<'a> {
    /// Compare just the forward views, preserving all three solve axes.
    pub fn forward_only(mut self) -> Self {
        self.forward_only = true;
        self
    }

    /// Signal once per search on the first worker's entry, before recursion.
    pub fn notify_start(mut self, sender: &'a Sender<()>) -> Self {
        self.started = Some(sender);
        self
    }
}

/// Totals for a single caller. Reuse a Search to include every practice retry.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub searches: usize,
    pub workers: usize,
    pub nodes: u64,
    pub dispatch: Duration,
    pub search: Duration,
    pub first: Option<Duration>,
    pub overruns: usize,
    pub drain: Duration,
    pub join: Duration,
    pub validation: Duration,
}

/// Worker-side writes happen only at thread entry, exit and solution/stop publication.
#[derive(Default)]
pub(super) struct Measurements {
    workers: AtomicUsize,
    nodes: AtomicU64,
    last_start_ns: AtomicU64,
    last_finish_ns: AtomicU64,
    pub first: OnceLock<Duration>,
    pub stop: OnceLock<Duration>,
}

impl Measurements {
    pub fn start(&self, elapsed: Duration, signal: Option<&Sender<()>>) {
        self.last_start_ns.fetch_max(elapsed.as_nanos() as u64, Relaxed);
        if self.workers.fetch_add(1, Relaxed) == 0
            && let Some(sender) = signal
        {
            let _ = sender.send(());
        }
    }

    pub fn finish(&self, elapsed: Duration, nodes: u32) {
        self.last_finish_ns.fetch_max(elapsed.as_nanos() as u64, Relaxed);
        self.nodes.fetch_add(u64::from(nodes), Relaxed);
    }
}

impl Stats {
    pub(super) fn record(&mut self, shared: &Shared, elapsed: Duration) {
        // Scope exit has joined all workers. No live readers need a shared stats lock.
        let m = &shared.measurements;
        self.searches += 1;
        self.workers += m.workers.load(Relaxed);
        self.nodes += m.nodes.load(Relaxed);
        self.dispatch += Duration::from_nanos(m.last_start_ns.load(Relaxed));
        self.search += elapsed;
        self.join += elapsed - Duration::from_nanos(m.last_finish_ns.load(Relaxed));
        if let Some(&first) = m.first.get() {
            *self.first.get_or_insert(Duration::ZERO) += first;
            self.overruns += usize::from(first > shared.limits.time);
        }
        if let Some(&stop) = m.stop.get() {
            self.drain += elapsed - stop;
        }
    }
}
