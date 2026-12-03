use super::game::{Phase, Round};
use crate::{
    model::{Condition, Counts, Layout, MENU_ITEMS, MouseButton, Point, Status, Task, Trial},
    storage::{self, Collection},
    training::{
        Action, ListGeometry, Plan, PlanContext, Profile, ValidationReport, ValidationResult,
    },
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::{BTreeSet, VecDeque},
    path::Path,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;

pub const VALIDATION_FILE: &str = "mouse-validation.json";
pub const UI_ROUNDS: usize = 5;
pub const VALIDATION_SEED: u64 = 0x4849_0000;

#[derive(Default)]
pub struct Playback {
    plan: Option<Plan>,
    applied: usize,
    pub trail: VecDeque<Point>,
}

impl Playback {
    pub fn tick(
        &mut self,
        profile: &Profile,
        round: &mut Round,
        layout: &Layout,
        at: u64,
    ) -> Result<bool> {
        let Some(cue) = round.cue else {
            return Ok(false);
        };
        if round.phase == Phase::Complete {
            return Ok(false);
        }
        if self.plan.is_none() {
            let anchor = &layout.displays[round.trial.condition.to];
            let list = match round.task() {
                Task::ScrollVertical | Task::ScrollHorizontal => {
                    let horizontal = round.task() == Task::ScrollHorizontal;
                    let row_px = round.row_size(anchor, horizontal);
                    let item = MENU_ITEMS
                        .iter()
                        .position(|&item| item == round.trial.prompt)
                        .context("Unknown list item")?;
                    Some(ListGeometry {
                        bounds: round.list_bounds(anchor, horizontal),
                        row_px,
                        max_offset_px: (MENU_ITEMS.len() - 4) as f64 * f64::from(row_px),
                        item,
                    })
                }
                _ => None,
            };
            self.plan = Some(profile.plan(
                PlanContext {
                    layout,
                    condition: round.trial.condition,
                    target: round.trial.target,
                    button: MouseButton::for_trial(&round.trial),
                    hold_us: round.trial.hold_us,
                    follow_us: round.trial.follow_us,
                    start: round.cursor,
                    drag_source: Some(round.home(&layout.displays[round.trial.condition.from])),
                    list,
                    double_click_us: unsafe { u64::from(GetDoubleClickTime()) * 1_000 },
                },
                round.trial.seed,
            )?);
        }
        let plan = self.plan.as_ref().unwrap();
        let mut changed = false;
        while let Some(step) = plan.events.get(self.applied) {
            if cue + step.t_us > at || round.phase == Phase::Complete {
                break;
            }
            if round.task() == Task::Hold
                && matches!(step.action, Action::Button { down: false, .. })
                && !round.release_was_rendered()
            {
                break;
            }
            match step.action {
                Action::Move { point } => {
                    round.mouse_motion(at, point, layout);
                    if self.trail.back() != Some(&point) {
                        if self.trail.len() == 26 {
                            self.trail.pop_front();
                        }
                        self.trail.push_back(point);
                    }
                }
                Action::Button {
                    point,
                    button,
                    down,
                } => {
                    round.mouse_button(at, button, down, point, layout);
                }
                Action::Wheel { delta, horizontal } => {
                    round.wheel(
                        at,
                        delta,
                        horizontal,
                        &layout.displays[round.trial.condition.to],
                    );
                }
            }
            self.applied += 1;
            changed = true;
        }
        if self.applied == plan.events.len()
            && round.phase == Phase::Play
            && at > cue + plan.events.last().map_or(0, |step| step.t_us) + 500_000
        {
            round.complete(at, Status::Miss, "planned_actions_ended_without_a_result");
            changed = true;
        }
        Ok(changed)
    }

    pub fn result(self, round: &Round, at: u64) -> Option<ValidationResult> {
        let (status, outcome) = round.outcome.as_ref()?;
        Some(ValidationResult {
            plan: self.plan?,
            recognized: *status == Status::Recognized,
            outcome: outcome.clone(),
            applied_events: self.applied,
            elapsed_us: at.saturating_sub(round.cue.unwrap_or(round.started)),
        })
    }
}

pub struct Run {
    pub generation: u64,
    pub conditions: Vec<Condition>,
    pub results: Vec<ValidationResult>,
    pub player: Playback,
}

impl Run {
    pub fn new(profile: &Profile, layout: &Layout, count: usize) -> Result<Self> {
        let fitted = profile.conditions(layout);
        ensure!(
            !fitted.is_empty(),
            "This display layout has no fitted mouse exercises. Use the collection's display setup or train it first."
        );
        let representative = [
            Task::Point,
            Task::Drag,
            Task::ScrollVertical,
            Task::Double,
            Task::Hold,
            Task::Read,
            Task::ScrollHorizontal,
        ];
        let mut seen = BTreeSet::new();
        let mut ordered: Vec<_> = representative
            .iter()
            .filter_map(|task| fitted.iter().find(|c| c.task == *task).copied())
            .collect();
        ordered.retain(|condition| seen.insert(*condition));
        ordered.extend(
            fitted
                .into_iter()
                .filter(|condition| seen.insert(*condition)),
        );
        let conditions = ordered.into_iter().cycle().take(count).collect();
        Ok(Self {
            generation: profile.trained_unix_ms,
            conditions,
            results: Vec::new(),
            player: Playback::default(),
        })
    }

    pub fn round(&mut self, layout: &Layout, index: usize, started: u64, seed: u64) -> Round {
        self.player = Playback::default();
        let condition = self.conditions[index];
        let trial = Trial::new(layout, condition, &Counts::default(), seed);
        let start = trial.start;
        Round::new(trial, &layout.displays[condition.to], started, start, true)
    }

    pub fn record(&mut self, round: &Round, at: u64) {
        if let Some(result) = std::mem::take(&mut self.player).result(round, at) {
            self.results.push(result);
        }
    }

    pub fn report(self, layout: &Layout) -> ValidationReport {
        ValidationReport {
            trained_unix_ms: self.generation,
            layout_key: layout.key(),
            layout: Some(layout.clone()),
            results: self.results,
        }
    }
}

pub fn train_latest(root: &Path) -> Result<()> {
    let manifest = storage::list(root)?
        .into_iter()
        .next()
        .context("No saved collection found")?;
    let collection = Collection::open(root, &manifest.collection_id)?;
    let profile = Profile::train(&collection)?;
    let layout = collection
        .sessions
        .iter()
        .rev()
        .find(|s| !profile.conditions(&s.layout).is_empty())
        .map(|s| &s.layout)
        .context("Missing fitted display layout")?;
    let count = profile.conditions(layout).len().clamp(1, 7);
    let report = validate_seeded(&profile, layout, count, VALIDATION_SEED)?;
    profile.save(&collection.path)?;
    storage::write_json(&collection.path.join(VALIDATION_FILE), &report)?;
    Ok(())
}

pub fn validate_seeded(
    profile: &Profile,
    layout: &Layout,
    count: usize,
    seed: u64,
) -> Result<ValidationReport> {
    let mut run = Run::new(profile, layout, count)?;
    for index in 0..count {
        let mut round = run.round(layout, index, 0, seed.wrapping_add(index as u64));
        for step in 0..3000 {
            let now = step * 15_000;
            round.tick(now, layout);
            let display = round.trial.condition.to;
            round.rendered(now, display);
            run.player.tick(profile, &mut round, layout, now)?;
            if round.phase == Phase::Complete {
                run.record(&round, now);
                break;
            }
        }
    }
    let report = run.report(layout);
    ensure!(
        report.results.len() == count,
        "A validation round could not finish"
    );
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Display, Options, Rect, SCHEMA_VERSION, Setup, Summary};
    use crate::storage::{Event, Session};
    use serde_json::json;
    use std::{
        collections::{BTreeMap, BTreeSet},
        fs,
        sync::Arc,
        time::Duration,
    };

    struct TestFolder(std::path::PathBuf);

    impl Drop for TestFolder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn trains_from_committed_trials_and_replays_seeded_rounds_without_saving_them_as_samples()
    -> Result<()> {
        let temp = TestFolder(std::env::temp_dir().join(format!("mouse-fit-{}", storage::id())));
        let bounds = Rect {
            left: 0,
            top: 0,
            right: 1200,
            bottom: 850,
        };
        let layout = Layout {
            outputs: 1,
            displays: vec![Display {
                device: "A".into(),
                name: "A".into(),
                bounds,
                primary: true,
                dpi: 96,
                rotation_degrees: 0,
                refresh_hz: 60,
                digitizers: vec![],
            }],
        };
        let key = layout.key();
        let condition = Condition {
            task: Task::Point,
            from: 0,
            to: 0,
        };
        let options = Options {
            setup: Setup::Single,
            tasks: BTreeSet::from([Task::Point]),
            displays: BTreeMap::new(),
        };
        let mut collection = Collection::create(&temp.0, "Test".into(), options)?;
        let collection_id = collection.manifest.collection_id.clone();
        for session_index in 0..2 {
            let session_id = storage::id();
            let folder = collection.start_session(Session {
                schema_version: SCHEMA_VERSION,
                collector_version: "test".into(),
                session_id: session_id.clone(),
                collection_id: collection_id.clone(),
                started_unix_ms: 1000 + session_index,
                qpc_origin: 0,
                qpc_frequency: 1_000_000,
                layout_key: key.clone(),
                layout: layout.clone(),
                settings: json!({}),
            })?;
            for i in 0..2 {
                let mut trial = Trial::new(&layout, condition, &Counts::default(), i);
                trial.variant = 0;
                let cue = 100_000 + i * 1_000_000;
                let press = cue + 560_000;
                let start = trial.start;
                let end = trial.target.center();
                let mut events = Vec::new();
                let mut event = |t_us, kind, data| {
                    events.push(Event {
                        t_us,
                        seq: events.len(),
                        kind,
                        data,
                    });
                };
                event(cue, "cue", json!({"cursor": start}));
                for phase in 1..=5 {
                    let p = Point {
                        x: start.x + (end.x - start.x) * phase / 5,
                        y: start.y + (end.y - start.y) * phase / 5,
                    };
                    event(
                        cue + 150_000 + phase as u64 * 75_000,
                        "raw_mouse",
                        json!({"cursor": p}),
                    );
                }
                event(
                    press,
                    "button_down",
                    json!({"button":"left", "position":end}),
                );
                event(
                    press + 75_000,
                    "button_up",
                    json!({"button":"left", "position":end}),
                );
                let summary = Summary {
                    trial_id: storage::id(),
                    session_id: session_id.clone(),
                    layout_key: key.clone(),
                    trial,
                    started_us: cue - 10_000,
                    cue_us: Some(cue),
                    finished_us: press + 80_000,
                    status: Status::Recognized,
                    practice: false,
                    outcome: "hit".into(),
                    events_dropped: 0,
                };
                storage::save_trial(&folder, summary, Arc::new(events))
                    .recv_timeout(Duration::from_secs(5))??;
            }
        }
        let collection = Collection::open(&temp.0, &collection_id)?;
        let trained = Profile::train(&collection)?;
        assert_eq!(trained.audit.fit_samples, 4);
        assert_eq!(trained.audit.excluded, 0);
        assert_eq!(trained.holdout.as_ref().unwrap().train_trials, 2);
        assert_eq!(trained.holdout.as_ref().unwrap().scored_approaches, 2);
        trained.save(&collection.path)?;
        let loaded = Profile::load(&collection.path)?;
        let first = validate_seeded(&loaded, &layout, 5, VALIDATION_SEED)?;
        let second = validate_seeded(&loaded, &layout, 5, VALIDATION_SEED)?;
        assert_eq!(first.results.len(), 5);
        let new_export = first.plan_file(&loaded, Some(&layout))?;
        let mut legacy = serde_json::to_value(&first)?;
        legacy.as_object_mut().unwrap().remove("layout");
        let legacy: ValidationReport = serde_json::from_value(legacy)?;
        assert_eq!(
            new_export.plans()?,
            legacy.plan_file(&loaded, Some(&layout))?.plans()?
        );
        assert_eq!(
            new_export.plans()?[0].events.len(),
            first.results[0].plan.events.len()
        );
        for (a, b) in first.results.iter().zip(second.results) {
            assert!(a.recognized && b.recognized);
            assert_eq!(a.plan.events, b.plan.events);
            assert_eq!(a.applied_events, a.plan.events.len());
        }
        let mut changed = layout.clone();
        changed.displays[0].name = "Windows assigned a different friendly name".into();
        let renamed = validate_seeded(&loaded, &changed, 1, VALIDATION_SEED)?;
        assert!(renamed.results[0].recognized);
        assert_eq!(
            renamed.results[0].plan.trained_layout_key.as_deref(),
            Some(key.as_str())
        );
        changed.displays[0].dpi = 144;
        assert!(loaded.conditions(&changed).is_empty());
        assert_eq!(
            Collection::open(&temp.0, &collection_id)?.summaries.len(),
            4
        );
        Ok(())
    }
}
