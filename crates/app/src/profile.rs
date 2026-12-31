//! Opt-in script telemetry. No save content, commands, labels or paths in the wire format.
//! A log boundary drains all observations, including late returns since the previous log.
use crate::game::{Game, Phase};
use bevy::prelude::*;
use bevy::render::{Render, RenderApp, RenderSystems};
use serde::Serialize;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::Instant;

pub const MAX_FRAMES: usize = 8192;
const MAX_EVENTS: usize = 512;

#[derive(Default, Serialize)]
struct Segment {
    render_us: Vec<u64>,
    transitions: Vec<&'static str>,
    page_rebuilds: u64,
    text_added: u64,
    text_changed: u64,
    jobs: u64,
    detach_us: Vec<u64>,
    worker_return_us: Vec<u64>,
    write_us: Vec<u64>,
    failed_writes: u64,
    dropped: u64,
}

static SEGMENT: LazyLock<Mutex<Segment>> = LazyLock::new(Mutex::default);

fn record<T>(values: &mut Vec<T>, value: T, limit: usize) -> u64 {
    if values.len() == limit {
        return 1;
    }
    values.push(value);
    0
}

pub fn install(app: &mut App) {
    app.add_systems(Last, observe);
    app.sub_app_mut(RenderApp).add_systems(Render, render.in_set(RenderSystems::Cleanup));
}

fn observe(
    game: Res<Game>,
    mut last: Local<Option<&'static str>>,
    added: Query<(), Added<Text>>,
    changed: Query<(), Changed<Text>>,
) {
    let phase = match game.phase() {
        Phase::Idle => "idle",
        Phase::Preparing => "preparing",
        Phase::Mixing { .. } => "mixing",
        Phase::Ready => "ready",
        Phase::Inspecting { .. } => "inspecting",
        Phase::Solving => "solving",
        Phase::Computing(_) => "computing",
        Phase::Playing(_) => "playing",
        Phase::Paused(_) => "paused",
        Phase::Done(_) => "done",
        Phase::Tutorial(_) => "tutorial",
        Phase::Demo { .. } => "demo",
    };
    let added = added.iter().count() as u64;
    let changed = changed.iter().count() as u64;
    let mut s = SEGMENT.lock().unwrap();
    s.text_added += added;
    s.text_changed += changed - added;
    if last.replace(phase) != Some(phase) {
        s.dropped += record(&mut s.transitions, phase, MAX_EVENTS);
    }
}

// CPU-side render schedule cadence. The compositor can present at a different rate.
fn render(mut last: Local<Option<Instant>>) {
    let now = Instant::now();
    if let Some(previous) = last.replace(now) {
        let mut s = SEGMENT.lock().unwrap();
        s.dropped += record(&mut s.render_us, (now - previous).as_micros() as u64, MAX_FRAMES);
    }
}

pub fn rebuild() {
    SEGMENT.lock().unwrap().page_rebuilds += 1;
}

pub fn write(started: Instant, ok: bool) {
    let elapsed = started.elapsed().as_micros() as u64;
    let mut s = SEGMENT.lock().unwrap();
    s.failed_writes += u64::from(!ok);
    s.dropped += record(&mut s.write_us, elapsed, MAX_EVENTS);
}

// Each job owns a distinct stop timestamp. A later request cannot steal a late return.
#[derive(Clone, Default)]
pub struct Stop(Arc<OnceLock<Instant>>);

impl Stop {
    pub fn spawn() -> Self {
        SEGMENT.lock().unwrap().jobs += 1;
        Self::default()
    }

    pub fn signal(&self) -> Instant {
        *self.0.get_or_init(Instant::now)
    }

    pub fn returned(&self) {
        let now = Instant::now();
        if let Some(delay) = self.0.get().and_then(|time| now.checked_duration_since(*time)) {
            let mut s = SEGMENT.lock().unwrap();
            s.dropped += record(&mut s.worker_return_us, delay.as_micros() as u64, MAX_EVENTS);
        }
    }
}

pub fn detached(started: Instant) {
    let elapsed = started.elapsed().as_micros() as u64;
    let mut s = SEGMENT.lock().unwrap();
    s.dropped += record(&mut s.detach_us, elapsed, MAX_EVENTS);
}

#[derive(Serialize)]
struct Report<'a> {
    version: u8,
    update_ms: &'a [f32],
    #[serde(flatten)]
    segment: Segment,
}

pub fn report(update_ms: &[f32], overflow: u64) {
    let mut segment = std::mem::take(&mut *SEGMENT.lock().unwrap());
    segment.dropped += overflow;
    let report = Report { version: 1, update_ms, segment };
    println!("rubic-profile {}", serde_json::to_string(&report).unwrap());
}

#[test]
fn bounded_samples_report_overflow_and_preserve_wire_keys() {
    let mut segment = Segment::default();
    for _ in 0..MAX_EVENTS + 2 {
        segment.dropped += record(&mut segment.write_us, 4, MAX_EVENTS);
    }
    assert_eq!(segment.write_us.len(), MAX_EVENTS);
    assert_eq!(segment.dropped, 2);
    let segment = Segment::default();
    let value = serde_json::to_value(Report { version: 1, update_ms: &[1.0], segment }).unwrap();
    assert_eq!(
        value,
        serde_json::json!({
            "version": 1, "update_ms": [1.0], "render_us": [], "transitions": [],
            "page_rebuilds": 0, "text_added": 0, "text_changed": 0, "jobs": 0,
            "detach_us": [], "worker_return_us": [], "write_us": [],
            "failed_writes": 0, "dropped": 0
        })
    );
}

#[test]
fn stop_is_local_to_the_cancelled_job() {
    let first = Stop::default();
    let worker = first.clone();
    let second = Stop::default();
    assert_eq!(first.signal(), worker.signal());
    assert!(second.0.get().is_none());
}
