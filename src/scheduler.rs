use crate::timeline::{EventKind, InputState, Timeline};
use anyhow::Result;
use serde::Serialize;

const CHECK_INTERVAL_US: u64 = 8_000;
const MAX_LATENESS_US: u64 = 150_000;

pub trait Clock {
    fn now_us(&self) -> u64;
    fn wait_us(&mut self, us: u64);
}

pub trait Backend {
    fn prepare(&mut self, _: &Timeline) -> Result<()> {
        Ok(())
    }

    fn check(&mut self) -> Result<()> {
        Ok(())
    }

    /// A successful dispatch accepts the entire event. A failed dispatch accepts none of it.
    fn dispatch(&mut self, event: &EventKind) -> Result<()>;

    fn release(&mut self, event: &EventKind) -> Result<()> {
        self.dispatch(event)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub status: Status,
    pub elapsed_us: u64,
    pub dispatches: Vec<Dispatch>,
    pub cleanup: Vec<Cleanup>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Dispatch {
    pub seq: usize,
    pub planned_us: u64,
    pub attempted_us: u64,
    pub finished_us: u64,
    pub accepted: bool,
}

#[derive(Debug, Serialize)]
pub struct Cleanup {
    pub event: EventKind,
    pub accepted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

pub fn play(
    plan: &Timeline,
    backend: &mut impl Backend,
    clock: &mut impl Clock,
    cancelled: impl Fn() -> bool,
) -> Result<Report> {
    plan.validate()?;
    backend.prepare(plan)?;
    let mut report = Report {
        status: Status::Completed,
        elapsed_us: 0,
        dispatches: Vec::with_capacity(plan.events.len()),
        cleanup: Vec::new(),
        error: None,
    };
    let origin = clock.now_us();
    let mut state = InputState::default();
    let play_events = || {
        for event in &plan.events {
            let attempted_us = loop {
                if cancelled() {
                    return Ok(Status::Cancelled);
                }
                backend.check()?;
                let now = clock.now_us().saturating_sub(origin);
                if now >= event.t_us {
                    break now;
                }
                clock.wait_us((event.t_us - now).min(CHECK_INTERVAL_US));
            };
            anyhow::ensure!(
                attempted_us - event.t_us <= MAX_LATENESS_US,
                "Playback fell behind at event {} by {} µs",
                event.seq + 1,
                attempted_us - event.t_us
            );
            let result = backend.dispatch(&event.kind);
            report.dispatches.push(Dispatch {
                seq: event.seq,
                planned_us: event.t_us,
                attempted_us,
                finished_us: clock.now_us().saturating_sub(origin),
                accepted: result.is_ok(),
            });
            result?;
            state
                .apply(&event.kind, plan.layout.as_ref())
                .expect("validated event sequence");
        }
        Ok(Status::Completed)
    };
    let result: Result<_> = { play_events }();
    match result {
        Ok(status) => report.status = status,
        Err(error) => {
            report.status = Status::Failed;
            report.error = Some(format!("{error:#}"));
        }
    }
    for event in state.releases() {
        let result = backend.release(&event);
        report.cleanup.push(Cleanup {
            event,
            accepted: result.is_ok(),
            error: result.err().map(|error| format!("{error:#}")),
        });
    }
    report.elapsed_us = clock.now_us().saturating_sub(origin);
    Ok(report)
}

pub fn dry_run(plan: &Timeline) -> Result<Report> {
    #[derive(Default)]
    struct VirtualClock(u64);
    impl Clock for VirtualClock {
        fn now_us(&self) -> u64 {
            self.0
        }
        fn wait_us(&mut self, us: u64) {
            self.0 += us;
        }
    }
    struct Sink;
    impl Backend for Sink {
        fn dispatch(&mut self, _: &EventKind) -> Result<()> {
            Ok(())
        }
    }
    play(plan, &mut Sink, &mut VirtualClock::default(), || false)
}
