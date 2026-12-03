use crate::{
    model::{Condition, Layout, MouseButton, Point, Rect, Status, Summary, Task},
    storage::{self, Collection, RecordedEvent},
    timeline::{
        BUNDLE_VERSION, EventKind, Generator, MAX_DURATION_US, MAX_EVENTS, PlanFile, Timeline,
        validate_layout,
    },
};
use anyhow::{Context, Result, ensure};
use rand::{RngExt, SeedableRng, rngs::SmallRng};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub const PROFILE_FILE: &str = "mouse-model.json";
pub const MODEL_VERSION: u32 = 1;
const PATH_STEPS: usize = 24;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Audit {
    pub rounds: usize,
    pub recognized: usize,
    pub misses: usize,
    pub excluded: usize,
    pub fit_samples: usize,
    pub sessions: usize,
    pub layouts: usize,
    pub early_movements: usize,
    pub truncated_tails: usize,
    pub by_task: BTreeMap<Task, usize>,
}

impl Audit {
    pub fn from_collection(collection: &Collection) -> Self {
        let mut audit = Self {
            excluded: collection.warnings.len(),
            ..Self::default()
        };
        let mut sessions = BTreeSet::new();
        let mut layouts = BTreeSet::new();
        for row in collection
            .summaries
            .iter()
            .filter(|row| row.trial.condition.task.mouse() && !row.practice)
        {
            audit.rounds += 1;
            sessions.insert(row.session_id.as_str());
            layouts.insert(row.layout_key.as_str());
            if row.usable() {
                if row.status == Status::Recognized {
                    audit.recognized += 1;
                    *audit.by_task.entry(row.trial.condition.task).or_default() += 1;
                } else {
                    audit.misses += 1;
                }
            } else {
                audit.excluded += 1;
            }
        }
        audit.sessions = sessions.len();
        audit.layouts = layouts.len();
        audit
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Holdout {
    pub train_trials: usize,
    pub test_trials: usize,
    pub scored_approaches: usize,
    pub session_split: bool,
    pub cue_to_action_mae_ms: Option<f64>,
    pub movement_mae_ms: Option<f64>,
    pub button_hold_mae_ms: Option<f64>,
    pub recorded_shape: Vec<[f64; 2]>,
    pub fitted_shape: Vec<[f64; 2]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Profile {
    pub model_version: u32,
    pub algorithm: String,
    pub collection_id: String,
    pub trained_unix_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_collection_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    legacy_collection_id: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    trial_ids: BTreeSet<String>,
    pub audit: Audit,
    pub holdout: Option<Holdout>,
    groups: Vec<Group>,
    fits: BTreeMap<String, TimingFit>,
    #[serde(default)]
    layouts: BTreeMap<String, Layout>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Group {
    layout_key: String,
    condition: Condition,
    samples: Vec<Sample>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Sample {
    approach: Motion,
    landing: [f64; 2],
    button: MouseButton,
    hold_us: u64,
    second_click: Option<[u64; 2]>,
    hold_after_cue_us: Option<u64>,
    drag: Option<Motion>,
    drop: [f64; 2],
    wheel: Vec<WheelSample>,
    pick: Option<Motion>,
    item: Option<usize>,
    tail: Option<Tail>,
}

impl Sample {
    fn valid(&self) -> bool {
        let motion = |m: &Motion| {
            m.onset_us <= MAX_DURATION_US
                && m.duration_us <= MAX_DURATION_US
                && m.difficulty.is_finite()
                && m.shape.len() == PATH_STEPS + 1
                && m.shape.iter().flatten().all(|value| value.abs() <= 2.0)
        };
        motion(&self.approach)
            && self.drag.as_ref().is_none_or(motion)
            && self.pick.as_ref().is_none_or(motion)
            && self
                .second_click
                .is_none_or(|times| times.into_iter().all(|us| us <= MAX_DURATION_US))
            && self.wheel.len() <= MAX_EVENTS
            && self
                .wheel
                .iter()
                .all(|wheel| wheel.at_us <= MAX_DURATION_US)
            && self.tail.as_ref().is_none_or(|tail| {
                tail.duration_us <= MAX_DURATION_US
                    && tail.offsets.len() <= MAX_EVENTS
                    && tail
                        .offsets
                        .iter()
                        .flatten()
                        .all(|value| value.abs() <= 1_000_000.0)
            })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Motion {
    onset_us: u64,
    duration_us: u64,
    difficulty: f64,
    shape: Vec<[f64; 2]>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Tail {
    duration_us: u64,
    // Monitor-local offsets in device-independent pixels.
    offsets: Vec<[f64; 2]>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct WheelSample {
    at_us: u64,
    delta: i16,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct TimingFit {
    bias_us: f64,
    slope_us: f64,
    reaction_us: u64,
}

impl TimingFit {
    fn new(motions: Vec<&Motion>) -> Self {
        let n = motions.len().max(1) as f64;
        let mean_x = motions.iter().map(|m| m.difficulty).sum::<f64>() / n;
        let mean_y = motions.iter().map(|m| m.duration_us as f64).sum::<f64>() / n;
        let covariance = motions
            .iter()
            .map(|m| (m.difficulty - mean_x) * (m.duration_us as f64 - mean_y))
            .sum::<f64>();
        let variance = motions
            .iter()
            .map(|m| (m.difficulty - mean_x).powi(2))
            .sum::<f64>();
        let slope_us = if variance > 0.2 {
            (covariance / variance).clamp(0.0, 350_000.0)
        } else {
            0.0
        };
        let mut reactions: Vec<_> = motions
            .iter()
            .map(|m| m.onset_us)
            .filter(|&us| us >= 80_000)
            .collect();
        reactions.sort_unstable();
        let reaction_us = reactions
            .get(reactions.len() / 2)
            .copied()
            .unwrap_or(280_000);
        Self {
            bias_us: (mean_y - slope_us * mean_x).max(45_000.0),
            slope_us,
            reaction_us,
        }
    }

    fn predict(self, difficulty: f64) -> f64 {
        (self.bias_us + self.slope_us * difficulty).clamp(70_000.0, 3_500_000.0)
    }

    fn adjusted(self, motion: &Motion, difficulty: f64) -> u64 {
        (motion.duration_us as f64 + self.predict(difficulty) - self.predict(motion.difficulty))
            .clamp(70_000.0, 3_500_000.0) as u64
    }

    fn reaction(self, motion: &Motion) -> u64 {
        if motion.onset_us >= 80_000 {
            motion.onset_us.min(3_000_000)
        } else {
            self.reaction_us
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    Move {
        point: Point,
    },
    Button {
        point: Point,
        button: MouseButton,
        down: bool,
    },
    Wheel {
        delta: i16,
        horizontal: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimedAction {
    pub t_us: u64,
    #[serde(flatten)]
    pub action: Action,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plan {
    pub seed: u64,
    pub layout_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trained_layout_key: Option<String>,
    pub condition: Condition,
    pub events: Vec<TimedAction>,
}

#[derive(Clone, Copy)]
pub struct ListGeometry {
    pub bounds: Rect,
    pub row_px: i32,
    pub max_offset_px: f64,
    pub item: usize,
}

pub struct PlanContext<'a> {
    pub layout: &'a Layout,
    pub condition: Condition,
    pub target: Rect,
    pub button: MouseButton,
    pub hold_us: u64,
    pub follow_us: u64,
    pub start: Point,
    pub drag_source: Option<Rect>,
    pub list: Option<ListGeometry>,
    pub double_click_us: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ValidationResult {
    pub plan: Plan,
    pub recognized: bool,
    pub outcome: String,
    pub applied_events: usize,
    pub elapsed_us: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ValidationReport {
    pub trained_unix_ms: u64,
    pub layout_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<Layout>,
    pub results: Vec<ValidationResult>,
}

impl ValidationReport {
    pub fn plan_file(&self, profile: &Profile, layout_hint: Option<&Layout>) -> Result<PlanFile> {
        ensure!(
            self.trained_unix_ms == profile.trained_unix_ms,
            "The model has changed. Run the tests again."
        );
        let layout = self.layout.as_ref()
            .or_else(|| layout_hint.filter(|layout| layout.key() == self.layout_key))
            .or_else(|| profile.layouts.get(&self.layout_key))
            .context("This older test run lacks a display snapshot. Run the tests again to export its plans.")?;
        ensure!(
            layout.key() == self.layout_key,
            "The test report and display snapshot disagree"
        );
        let mut plans = Vec::with_capacity(self.results.len());
        for result in &self.results {
            plans.push(result.plan.timeline(profile, layout)?);
        }
        Ok(PlanFile::Bundle {
            bundle_version: BUNDLE_VERSION,
            plans,
        })
    }
}

impl Plan {
    pub fn timeline(&self, profile: &Profile, layout: &Layout) -> Result<Timeline> {
        ensure!(
            layout.key() == self.layout_key,
            "The plan and display snapshot disagree"
        );
        let mut timeline = Timeline::new(
            Generator::MouseModel {
                version: profile.model_version,
                trained_unix_ms: profile.trained_unix_ms,
                fitted_layout_key: self
                    .trained_layout_key
                    .clone()
                    .unwrap_or_else(|| self.layout_key.clone()),
                condition: self.condition,
            },
            self.seed,
            Some(layout.clone()),
        );
        let mut cursor = None;
        for event in &self.events {
            let kind = match event.action {
                Action::Move { point } => {
                    cursor = Some(point);
                    EventKind::MouseMove { point }
                }
                Action::Button {
                    point,
                    button,
                    down,
                } => {
                    if cursor != Some(point) {
                        timeline.push(event.t_us, EventKind::MouseMove { point });
                        cursor = Some(point);
                    }
                    EventKind::MouseButton { button, down }
                }
                Action::Wheel { delta, horizontal } => EventKind::MouseWheel { delta, horizontal },
            };
            timeline.push(event.t_us, kind);
        }
        timeline.validate()?;
        Ok(timeline)
    }
}

struct Row {
    layout: String,
    session: String,
    condition: Condition,
    sample: Sample,
}

impl Profile {
    pub fn train(collection: &Collection) -> Result<Self> {
        Self::fit(collection, None)
    }

    pub fn fit(collection: &Collection, base: Option<Self>) -> Result<Self> {
        let collection_id = &collection.manifest.collection_id;
        let legacy_collection_id = base.as_ref().and_then(|profile| {
            profile.legacy_collection_id.clone().or_else(|| {
                profile.trial_ids.is_empty().then(|| {
                    profile
                        .source_collection_id
                        .as_ref()
                        .unwrap_or(&profile.collection_id)
                        .clone()
                })
            })
        });
        ensure!(
            legacy_collection_id.as_ref() != Some(collection_id),
            "This older mouse model does not identify its original rounds. Fine-tune it with a new collection or train from scratch."
        );
        let mut audit = Audit::from_collection(collection);
        let mut rows = Vec::new();
        let mut trial_ids = base
            .as_ref()
            .map_or_else(BTreeSet::new, |p| p.trial_ids.clone());
        let mut layouts = base
            .as_ref()
            .map_or_else(BTreeMap::new, |p| p.layouts.clone());
        let sessions: BTreeMap<_, _> = collection
            .sessions
            .iter()
            .map(|s| (s.session_id.as_str(), s))
            .collect();
        let mut candidates: Vec<_> = collection
            .summaries
            .iter()
            .filter(|s| s.trial.condition.task.mouse() && s.usable())
            .collect();
        candidates.sort_by(|a, b| {
            (&a.session_id, a.started_us, &a.trial_id).cmp(&(
                &b.session_id,
                b.started_us,
                &b.trial_id,
            ))
        });
        for summary in candidates {
            if trial_ids.contains(&summary.trial_id) {
                continue;
            }
            let Some(session) = sessions.get(summary.session_id.as_str()) else {
                audit.excluded += 1;
                continue;
            };
            let result = collection.trial_events(summary).and_then(|events| {
                ensure!(
                    events.iter().filter(|e| e.kind == "cue").count() == 1
                        && events.iter().any(|e| e.kind == "raw_mouse"),
                    "Missing cue or raw motion"
                );
                if summary.status != Status::Recognized {
                    return Ok(None);
                }
                let sample = read_sample(summary, &session.layout, &events)?;
                Ok(Some((
                    sample,
                    events.iter().any(|e| {
                        e.kind == "post_click_end" && e.data["reason"] != "observation_elapsed"
                    }),
                )))
            });
            match result {
                Ok(Some((sample, truncated))) => {
                    trial_ids.insert(summary.trial_id.clone());
                    audit.early_movements += usize::from(sample.approach.onset_us < 80_000);
                    audit.truncated_tails += usize::from(truncated);
                    let layout = layouts
                        .get_key_value(&session.layout_key)
                        .or_else(|| {
                            layouts
                                .iter()
                                .find(|(_, layout)| same_mouse_geometry(layout, &session.layout))
                        })
                        .map(|(key, _)| key.clone())
                        .unwrap_or_else(|| session.layout_key.clone());
                    layouts
                        .entry(layout.clone())
                        .or_insert_with(|| session.layout.clone());
                    rows.push(Row {
                        layout,
                        session: summary.session_id.clone(),
                        condition: summary.trial.condition,
                        sample,
                    });
                }
                Ok(None) => {}
                Err(_) => audit.excluded += 1,
            }
        }
        if base.is_some() {
            ensure!(
                !rows.is_empty(),
                "Collect a new successful mouse round to fine-tune this profile"
            );
        } else {
            ensure!(
                rows.len() >= 3,
                "Collect at least three successful mouse rounds with timing and raw motion before training"
            );
        }
        audit.fit_samples = rows.len();
        audit.layouts = layouts.len();
        let recent = collection
            .sessions
            .iter()
            .rev()
            .find(|s| rows.iter().any(|r| r.session == s.session_id))
            .map(|s| s.session_id.as_str());
        let heldout = recent.and_then(|id| {
            let (training, test): (Vec<_>, Vec<_>) = rows.iter().partition(|row| row.session != id);
            if training.is_empty() || test.is_empty() {
                return None;
            }
            Some(evaluate(&training, &test))
        });
        let mut fits = fit_layouts(rows.iter());
        let mut groups = BTreeMap::<_, Vec<_>>::new();
        for row in rows {
            groups
                .entry((row.layout, row.condition))
                .or_default()
                .push(row.sample);
        }
        let trained_unix_ms = base.as_ref().map_or_else(storage::unix_ms, |p| {
            storage::unix_ms().max(p.trained_unix_ms.saturating_add(1))
        });
        let holdout = if let Some(previous) = base {
            for group in previous.groups {
                groups
                    .entry((group.layout_key, group.condition))
                    .or_default()
                    .extend(group.samples);
            }
            let mut motions = BTreeMap::<_, Vec<_>>::new();
            for ((layout_key, condition), samples) in &groups {
                let values = motions.entry(layout_key).or_default();
                if !matches!(
                    condition.task,
                    Task::ScrollHorizontal | Task::ScrollVertical
                ) {
                    values.extend(samples.iter().map(|s| &s.approach));
                }
            }
            fits = motions
                .into_iter()
                .map(|(key, values)| (key.clone(), TimingFit::new(values)))
                .collect();
            audit.fit_samples = groups.values().map(Vec::len).sum();
            None
        } else {
            heldout
        };
        let groups = groups
            .into_iter()
            .map(|((layout_key, condition), samples)| Group {
                layout_key,
                condition,
                samples,
            })
            .collect();
        Ok(Self {
            model_version: MODEL_VERSION,
            algorithm: "Fitts timing and geometry-conditioned empirical trajectories".into(),
            collection_id: collection_id.clone(),
            trained_unix_ms,
            source_collection_id: None,
            legacy_collection_id,
            trial_ids,
            audit,
            holdout,
            groups,
            fits,
            layouts,
        })
    }

    pub fn load(folder: &Path) -> Result<Self> {
        Self::load_file(&folder.join(PROFILE_FILE))
    }

    pub fn load_file(path: &Path) -> Result<Self> {
        let profile: Self = storage::read_json(path)?;
        ensure!(
            profile.model_version == MODEL_VERSION
                && uuid::Uuid::parse_str(&profile.collection_id).is_ok()
                && !profile.groups.is_empty()
                && profile
                    .trial_ids
                    .iter()
                    .all(|id| uuid::Uuid::parse_str(id).is_ok()),
            "Unsupported mouse model format"
        );
        for layout in profile.layouts.values() {
            validate_layout(layout)?;
        }
        for group in &profile.groups {
            ensure!(
                group.condition.task.mouse()
                    && profile.fits.contains_key(&group.layout_key)
                    && !group.samples.is_empty()
                    && group.samples.iter().all(Sample::valid),
                "Invalid mouse model sample group"
            );
        }
        Ok(profile)
    }

    pub fn save(&self, folder: &Path) -> Result<()> {
        self.save_file(&folder.join(PROFILE_FILE))
    }

    pub fn save_file(&self, path: &Path) -> Result<()> {
        storage::write_json(path, self)
    }

    pub fn attach_to_collection(&mut self, collection_id: &str) {
        if self.collection_id != collection_id {
            self.source_collection_id
                .get_or_insert_with(|| self.collection_id.clone());
            self.collection_id = collection_id.to_owned();
        }
    }

    pub fn layouts(&self) -> &BTreeMap<String, Layout> {
        &self.layouts
    }

    pub fn conditions(&self, layout: &Layout) -> Vec<Condition> {
        let layout_key = layout.key();
        let Some(fitted_key) = self.fitted_key(layout, &layout_key) else {
            return Vec::new();
        };
        self.groups
            .iter()
            .filter(|g| {
                g.layout_key == fitted_key
                    && !g.samples.is_empty()
                    && g.condition.from < layout.displays.len()
                    && g.condition.to < layout.displays.len()
            })
            .map(|g| g.condition)
            .collect()
    }

    pub fn plot(&self) -> (Vec<[f64; 2]>, Vec<[f64; 2]>) {
        if let Some(holdout) = &self.holdout
            && !holdout.recorded_shape.is_empty()
        {
            return (holdout.recorded_shape.clone(), holdout.fitted_shape.clone());
        }
        let path = self
            .groups
            .iter()
            .flat_map(|g| &g.samples)
            .next()
            .map(|s| s.approach.shape.clone())
            .unwrap_or_default();
        (Vec::new(), path)
    }

    pub fn plan(&self, context: PlanContext<'_>, seed: u64) -> Result<Plan> {
        let layout_key = context.layout.key();
        let fitted_key = self
            .fitted_key(context.layout, &layout_key)
            .context("This display layout has no fitted model")?;
        let condition = context.condition;
        let group = self
            .groups
            .iter()
            .find(|g| g.layout_key == fitted_key && g.condition == condition)
            .context("This exercise and display layout have no trained samples")?;
        let fit = *self
            .fits
            .get(fitted_key)
            .context("Missing layout timing fit")?;
        let button = context.button;
        let anchor = match (condition.task, context.list) {
            (Task::Drag, _) => context
                .drag_source
                .context("Supply the drag source rectangle")?,
            (_, Some(list)) => list.bounds,
            _ => context.target,
        };
        let new_difficulty = difficulty(context.start, anchor);
        let mut choices: Vec<_> = group.samples.iter().collect();
        choices.sort_by(|a, b| {
            let score = |s: &Sample| {
                (s.approach.difficulty - new_difficulty).abs()
                    + if s.button != button { 1.25 } else { 0.0 }
                    + match (s.item, context.list) {
                        (Some(i), Some(list)) => i.abs_diff(list.item) as f64 / 3.0,
                        _ => 0.0,
                    }
            };
            score(a).total_cmp(&score(b))
        });
        ensure!(!choices.is_empty(), "No fitted trajectory for the exercise");
        let mut rng = SmallRng::seed_from_u64(seed);
        let sample = choices[rng.random_range(0..choices.len().min(3))];
        let landing = anchor_position(anchor, sample.landing);
        let mut events = Vec::new();
        let mut at = fit.reaction(&sample.approach);
        let approach_duration = fit.adjusted(&sample.approach, new_difficulty);
        append_motion(
            &mut events,
            context.layout,
            &sample.approach,
            context.start,
            landing,
            at,
            approach_duration,
        );
        at += approach_duration;
        let mut point = landing;
        if let Some(list) = context.list {
            point = append_scroll(&mut events, &context, list, sample, &mut at, landing)?;
        }
        events.push(button_at(at, point, button, true));
        if condition.task == Task::Drag {
            let drag = sample.drag.as_ref().context("Missing drag trace")?;
            let end = anchor_position(context.target, sample.drop);
            let scale = (point.distance(end) / drag.difficulty.max(1.0))
                .sqrt()
                .clamp(0.6, 1.8);
            let time = (drag.duration_us as f64 * scale) as u64;
            append_motion(&mut events, context.layout, drag, point, end, at + 1, time);
            at += time + 1;
            point = end;
        } else {
            at += if condition.task == Task::Hold {
                context.hold_us
                    + sample
                        .hold_after_cue_us
                        .unwrap_or(160_000)
                        .clamp(80_000, 1_500_000)
            } else {
                sample.hold_us.clamp(25_000, 400_000)
            };
        }
        events.push(button_at(at, point, button, false));
        if condition.task == Task::Double {
            let [gap, hold] = sample.second_click.context("Missing second click")?;
            let total = (gap + hold).clamp(
                50_000,
                context.double_click_us.saturating_sub(25_000).max(50_000),
            );
            at += gap.clamp(15_000, total - 25_000);
            events.push(button_at(at, point, button, true));
            at += total - gap.clamp(15_000, total - 25_000);
            events.push(button_at(at, point, button, false));
        }
        if let Some(tail) = &sample.tail
            && context.follow_us > 10_000
        {
            let display = &context.layout.displays[condition.to];
            let duration = tail
                .duration_us
                .min(context.follow_us.saturating_sub(10_000));
            let ratio = f64::from(display.dpi) / 96.0;
            for (index, offset) in tail.offsets.iter().enumerate().skip(1) {
                let x = point.x + (offset[0] * ratio).round() as i32;
                let y = point.y + (offset[1] * ratio).round() as i32;
                let point = legal_point(context.layout, Point { x, y });
                events.push(TimedAction {
                    t_us: at + duration * index as u64 / (tail.offsets.len() - 1) as u64,
                    action: Action::Move { point },
                });
            }
        }
        Ok(Plan {
            seed,
            trained_layout_key: (layout_key != fitted_key).then(|| fitted_key.to_owned()),
            layout_key,
            condition,
            events,
        })
    }

    fn fitted_key(&self, layout: &Layout, exact_key: &str) -> Option<&str> {
        self.fits
            .get_key_value(exact_key)
            .map(|(key, _)| key.as_str())
            .or_else(|| {
                self.layouts
                    .iter()
                    .find(|(_, fitted)| same_mouse_geometry(fitted, layout))
                    .map(|(key, _)| key.as_str())
            })
    }
}

fn same_mouse_geometry(a: &Layout, b: &Layout) -> bool {
    a.outputs == b.outputs
        && a.displays.len() == b.displays.len()
        && a.displays.iter().zip(&b.displays).all(|(a, b)| {
            a.bounds == b.bounds
                && a.primary == b.primary
                && a.dpi == b.dpi
                && a.rotation_degrees == b.rotation_degrees
                && a.refresh_hz == b.refresh_hz
        })
}

fn fit_layouts<'a>(rows: impl Iterator<Item = &'a Row>) -> BTreeMap<String, TimingFit> {
    let mut by_layout = BTreeMap::<_, Vec<_>>::new();
    for row in rows {
        if !matches!(
            row.condition.task,
            Task::ScrollHorizontal | Task::ScrollVertical
        ) {
            by_layout
                .entry(row.layout.clone())
                .or_default()
                .push(&row.sample.approach);
        } else {
            by_layout.entry(row.layout.clone()).or_default();
        }
    }
    by_layout
        .into_iter()
        .map(|(layout, motions)| (layout, TimingFit::new(motions)))
        .collect()
}

fn evaluate(training: &[&Row], test: &[&Row]) -> Holdout {
    let fits = fit_layouts(training.iter().copied());
    let mut scored = 0;
    let mut cue_error = 0.0;
    let mut movement_error = 0.0;
    let mut hold_error = 0.0;
    let mut recorded_shape = Vec::new();
    let mut fitted_shape = Vec::new();
    for row in test
        .iter()
        .filter(|r| matches!(r.condition.task, Task::Point | Task::Read | Task::Double))
    {
        let Some(fit) = fits.get(&row.layout).copied() else {
            continue;
        };
        let Some(closest) = training
            .iter()
            .filter(|r| r.layout == row.layout && r.condition == row.condition)
            .min_by(|a, b| {
                (a.sample.approach.difficulty - row.sample.approach.difficulty)
                    .abs()
                    .total_cmp(
                        &(b.sample.approach.difficulty - row.sample.approach.difficulty).abs(),
                    )
            })
        else {
            continue;
        };
        if row.sample.approach.onset_us < 80_000 {
            continue;
        }
        let predicted = fit.adjusted(&closest.sample.approach, row.sample.approach.difficulty);
        let measured = row.sample.approach.duration_us;
        let latency = fit.reaction_us;
        cue_error +=
            (predicted + latency).abs_diff(measured + row.sample.approach.onset_us) as f64 / 1000.0;
        movement_error += predicted.abs_diff(measured) as f64 / 1000.0;
        hold_error += closest.sample.hold_us.abs_diff(row.sample.hold_us) as f64 / 1000.0;
        scored += 1;
        if recorded_shape.is_empty() && row.condition.task == Task::Point {
            recorded_shape.clone_from(&row.sample.approach.shape);
            fitted_shape.clone_from(&closest.sample.approach.shape);
        }
    }
    let mean = |total| (scored > 0).then(|| total / scored as f64);
    Holdout {
        train_trials: training.len(),
        test_trials: test.len(),
        scored_approaches: scored,
        session_split: true,
        cue_to_action_mae_ms: mean(cue_error),
        movement_mae_ms: mean(movement_error),
        button_hold_mae_ms: mean(hold_error),
        recorded_shape,
        fitted_shape,
    }
}

fn read_sample(summary: &Summary, layout: &Layout, events: &[RecordedEvent]) -> Result<Sample> {
    let task = summary.trial.condition.task;
    let display = layout
        .displays
        .get(summary.trial.condition.to)
        .context("Missing target display")?;
    let home = layout
        .displays
        .get(summary.trial.condition.from)
        .context("Missing source display")?;
    let cue = events
        .iter()
        .find(|e| e.kind == "cue")
        .context("Missing cue")?;
    let start = read_point(&cue.data, "cursor")?;
    let button = events
        .iter()
        .find(|e| e.kind == "round_started")
        .and_then(|e| e.data["required_button"].as_str())
        .map(MouseButton::from_label)
        .unwrap_or_else(|| MouseButton::for_trial(&summary.trial));
    let pairs = click_pairs(events, cue.t_us, button);
    let (press, release) = *pairs
        .first()
        .context("Missing paired button press and release")?;
    let hit = read_point(&press.data, "position")?;
    let release_point = read_point(&release.data, "position")?;
    let source = Rect::centered(summary.trial.start, home.px(46), home.px(46));
    let trace = collect_trace(events);
    let wheel_events: Vec<_> = events
        .iter()
        .filter(|e| e.kind == "wheel" && e.t_us >= cue.t_us && e.t_us <= press.t_us)
        .collect();
    let mut wheel = Vec::new();
    let mut pick = None;
    let mut item = None;
    let (first, first_point, anchor) = match task {
        Task::ScrollVertical | Task::ScrollHorizontal => {
            let first = *wheel_events.first().context("Missing wheel burst")?;
            let last = *wheel_events.last().unwrap();
            let horizontal = task == Task::ScrollHorizontal;
            wheel = wheel_events
                .iter()
                .filter_map(|e| {
                    let value = e.data["delta"].as_i64()? as i16;
                    (e.data["horizontal"].as_bool()? == horizontal && value != 0).then_some(
                        WheelSample {
                            at_us: e.t_us - first.t_us,
                            delta: value,
                        },
                    )
                })
                .collect();
            ensure!(
                !wheel.is_empty(),
                "Missing wheel deltas in the requested direction"
            );
            let point = read_point(&first.data, "position")?;
            let last_point = read_point(&last.data, "position")?;
            pick = Some(make_motion(
                last.t_us, last_point, press.t_us, hit, 0.0, &trace, 0,
            ));
            item = crate::model::MENU_ITEMS
                .iter()
                .position(|&label| label == summary.trial.prompt);
            (first.t_us, point, list_bounds(display, horizontal))
        }
        Task::Drag => (press.t_us, hit, source),
        _ => (press.t_us, hit, summary.trial.target),
    };
    ensure!(
        first >= cue.t_us && release.t_us >= press.t_us,
        "Invalid phase timing"
    );
    let approach = make_motion(
        cue.t_us,
        start,
        first,
        first_point,
        difficulty(start, anchor),
        &trace,
        display.px(5),
    );
    let drag = (task == Task::Drag).then(|| {
        make_motion(
            press.t_us,
            hit,
            release.t_us,
            release_point,
            hit.distance(release_point),
            &trace,
            0,
        )
    });
    let second_click = if task == Task::Double {
        let (a, b) = *pairs.get(1).context("Missing second click pair")?;
        Some([
            a.t_us.saturating_sub(release.t_us),
            b.t_us.saturating_sub(a.t_us),
        ])
    } else {
        None
    };
    let hold_after_cue_us = events
        .iter()
        .find(|e| e.kind == "release_cue")
        .map(|e| release.t_us.saturating_sub(e.t_us));
    let tail = read_tail(events, &trace, display.dpi);
    Ok(Sample {
        approach,
        landing: offset(anchor, first_point),
        button,
        hold_us: release.t_us - press.t_us,
        second_click,
        hold_after_cue_us,
        drag,
        drop: offset(summary.trial.target, release_point),
        wheel,
        pick,
        item,
        tail,
    })
}

fn click_pairs(
    events: &[RecordedEvent],
    cue: u64,
    button: MouseButton,
) -> Vec<(&RecordedEvent, &RecordedEvent)> {
    let mut pairs = Vec::new();
    let mut down = None;
    for event in events.iter().filter(|e| e.t_us >= cue) {
        if event.kind == "post_click_begin" {
            break;
        }
        if event.data["button"] != button.label() {
            continue;
        }
        if event.kind == "button_down" {
            down = Some(event);
        }
        if event.kind == "button_up"
            && let Some(press) = down.take()
        {
            pairs.push((press, event));
        }
    }
    pairs
}

fn collect_trace(events: &[RecordedEvent]) -> Vec<(u64, Point)> {
    events
        .iter()
        .filter_map(|e| {
            let member = match e.kind.as_str() {
                "cursor" => "position",
                "raw_mouse" => "cursor",
                _ => return None,
            };
            read_point(&e.data, member)
                .ok()
                .map(|point| (e.t_us, point))
        })
        .collect()
}

fn read_point(data: &serde_json::Value, name: &str) -> Result<Point> {
    serde_json::from_value(data[name].clone()).context("Missing cursor coordinate")
}

fn make_motion(
    start_us: u64,
    start: Point,
    end_us: u64,
    end: Point,
    difficulty: f64,
    trace: &[(u64, Point)],
    threshold: i32,
) -> Motion {
    let end_us = end_us.max(start_us + 1);
    let through = trace.partition_point(|(at, _)| *at < start_us);
    let until = trace.partition_point(|(at, _)| *at <= end_us);
    let observed = &trace[through..until];
    let onset = if threshold == 0 {
        start_us
    } else {
        observed
            .iter()
            .enumerate()
            .find(|(index, (_, p))| {
                start.distance(*p) >= f64::from(threshold)
                    && observed
                        .iter()
                        .skip(*index + 1)
                        .take(10)
                        .any(|(_, q)| start.distance(*q) >= f64::from(threshold * 2))
            })
            .map_or(start_us, |(_, row)| row.0)
    };
    let points = resample(trace, onset, start, end_us, end);
    let dx = f64::from(end.x - start.x);
    let dy = f64::from(end.y - start.y);
    let squared = dx * dx + dy * dy;
    let shape = if squared >= 4.0 {
        points
            .into_iter()
            .map(|p| {
                let x = p[0] - f64::from(start.x);
                let y = p[1] - f64::from(start.y);
                [
                    ((x * dx + y * dy) / squared).clamp(-0.75, 1.75),
                    ((y * dx - x * dy) / squared).clamp(-0.9, 0.9),
                ]
            })
            .collect()
    } else {
        (0..=PATH_STEPS)
            .map(|i| [i as f64 / PATH_STEPS as f64, 0.0])
            .collect()
    };
    Motion {
        onset_us: onset.saturating_sub(start_us),
        duration_us: end_us.saturating_sub(onset).max(1),
        difficulty,
        shape,
    }
}

fn resample(
    trace: &[(u64, Point)],
    start_us: u64,
    start: Point,
    end_us: u64,
    end: Point,
) -> Vec<[f64; 2]> {
    let lo = trace.partition_point(|(t, _)| *t <= start_us);
    let hi = trace.partition_point(|(t, _)| *t < end_us).max(lo);
    let mut points = vec![(start_us, start)];
    points.extend_from_slice(&trace[lo..hi]);
    points.push((end_us, end));
    (0..=PATH_STEPS)
        .map(|i| {
            let at = start_us + (end_us - start_us) * i as u64 / PATH_STEPS as u64;
            let upper = points
                .partition_point(|(us, _)| *us <= at)
                .clamp(1, points.len() - 1);
            let (t1, p1) = points[upper - 1];
            let (t2, p2) = points[upper];
            let ratio = at.saturating_sub(t1) as f64 / t2.saturating_sub(t1).max(1) as f64;
            [
                f64::from(p1.x) + f64::from(p2.x - p1.x) * ratio,
                f64::from(p1.y) + f64::from(p2.y - p1.y) * ratio,
            ]
        })
        .collect()
}

fn read_tail(events: &[RecordedEvent], trace: &[(u64, Point)], dpi: u32) -> Option<Tail> {
    let start = events.iter().find(|e| e.kind == "post_click_begin")?;
    let end = events
        .iter()
        .find(|e| e.kind == "post_click_end" && e.data["reason"] == "observation_elapsed")?;
    if end.t_us.saturating_sub(start.t_us) < 250_000 {
        return None;
    }
    let a = read_point(&start.data, "position").ok()?;
    let b = read_point(&end.data, "position").ok()?;
    let factor = 96.0 / f64::from(dpi.max(1));
    let offsets = resample(trace, start.t_us, a, end.t_us, b)
        .into_iter()
        .map(|p| {
            [
                (p[0] - f64::from(a.x)) * factor,
                (p[1] - f64::from(a.y)) * factor,
            ]
        })
        .collect();
    Some(Tail {
        duration_us: end.t_us - start.t_us,
        offsets,
    })
}

fn difficulty(start: Point, target: Rect) -> f64 {
    (1.0 + start.distance(target.center()) / f64::from(target.width().min(target.height()).max(1)))
        .log2()
}

fn offset(rect: Rect, point: Point) -> [f64; 2] {
    let center = rect.center();
    [
        f64::from(point.x - center.x) / f64::from(rect.width().max(1)),
        f64::from(point.y - center.y) / f64::from(rect.height().max(1)),
    ]
}

fn anchor_position(rect: Rect, offset: [f64; 2]) -> Point {
    let center = rect.center();
    rect.clip_point(Point {
        x: center.x + (offset[0].clamp(-0.43, 0.43) * f64::from(rect.width())).round() as i32,
        y: center.y + (offset[1].clamp(-0.43, 0.43) * f64::from(rect.height())).round() as i32,
    })
}

fn append_motion(
    events: &mut Vec<TimedAction>,
    layout: &Layout,
    motion: &Motion,
    start: Point,
    end: Point,
    at: u64,
    duration: u64,
) {
    let dx = f64::from(end.x - start.x);
    let dy = f64::from(end.y - start.y);
    let last = motion.shape.len().saturating_sub(1).max(1);
    for (index, sample) in motion.shape.iter().enumerate().skip(1) {
        let point = if index == last {
            end
        } else {
            legal_point(
                layout,
                Point {
                    x: start.x + (dx * sample[0] - dy * sample[1]).round() as i32,
                    y: start.y + (dy * sample[0] + dx * sample[1]).round() as i32,
                },
            )
        };
        events.push(TimedAction {
            t_us: at + duration * index as u64 / last as u64,
            action: Action::Move { point },
        });
    }
}

fn button_at(t_us: u64, point: Point, button: MouseButton, down: bool) -> TimedAction {
    TimedAction {
        t_us,
        action: Action::Button {
            point,
            button,
            down,
        },
    }
}

fn legal_point(layout: &Layout, point: Point) -> Point {
    if layout.display_at(point).is_some() {
        return point;
    }
    layout
        .displays
        .iter()
        .map(|display| display.bounds.clip_point(point))
        .min_by(|a, b| point.distance(*a).total_cmp(&point.distance(*b)))
        .unwrap_or(point)
}

pub fn list_bounds(display: &crate::model::Display, horizontal: bool) -> Rect {
    let panel = display.exercise_panel();
    Rect {
        left: panel.left + display.px(13),
        top: panel.top + display.px(57),
        right: panel.right - display.px(13),
        bottom: panel.top + display.px(if horizontal { 146 } else { 262 }),
    }
}

pub fn scroll_offset(
    current: f64,
    native_delta: i16,
    horizontal: bool,
    row_px: i32,
    max_px: f64,
) -> f64 {
    let direction = if horizontal { 1.0 } else { -1.0 };
    (current + direction * f64::from(native_delta) / 120.0 * f64::from(row_px) * 1.4)
        .clamp(0.0, max_px)
}

fn append_scroll(
    events: &mut Vec<TimedAction>,
    context: &PlanContext<'_>,
    list: ListGeometry,
    sample: &Sample,
    at: &mut u64,
    start: Point,
) -> Result<Point> {
    ensure!(
        list.row_px > 0 && !sample.wheel.is_empty(),
        "Invalid scroll layout"
    );
    let horizontal = context.condition.task == Task::ScrollHorizontal;
    let mut offset = 0.0;
    let first = *at;
    for wheel in &sample.wheel {
        *at = first + wheel.at_us;
        events.push(TimedAction {
            t_us: *at,
            action: Action::Wheel {
                delta: wheel.delta,
                horizontal,
            },
        });
        offset = scroll_offset(
            offset,
            wheel.delta,
            horizontal,
            list.row_px,
            list.max_offset_px,
        );
    }
    let visible = if horizontal {
        list.bounds.width()
    } else {
        list.bounds.height()
    };
    let item_center = (list.item as f64 + 0.5) * f64::from(list.row_px);
    if item_center - offset < 8.0 || item_center - offset > f64::from(visible - 8) {
        let desired = (item_center - f64::from(visible) / 2.0).clamp(0.0, list.max_offset_px);
        let direction = if horizontal { 1.0 } else { -1.0 };
        let delta = ((desired - offset) * 120.0 * direction / (f64::from(list.row_px) * 1.4))
            .round() as i16;
        if delta != 0 {
            *at += 120_000;
            events.push(TimedAction {
                t_us: *at,
                action: Action::Wheel { delta, horizontal },
            });
            offset = scroll_offset(offset, delta, horizontal, list.row_px, list.max_offset_px);
        }
    }
    let coordinate = (item_center - offset.floor()).floor() as i32;
    ensure!(
        (0..visible).contains(&coordinate),
        "The fitted scroll could not reveal the requested item"
    );
    let center = list.bounds.center();
    let picked = if horizontal {
        Point {
            x: list.bounds.left + coordinate,
            y: center.y,
        }
    } else {
        Point {
            x: center.x,
            y: list.bounds.top + coordinate,
        }
    };
    if let Some(motion) = &sample.pick {
        let duration = motion.duration_us.clamp(80_000, 1_900_000);
        append_motion(
            events,
            context.layout,
            motion,
            start,
            picked,
            *at + 30_000,
            duration,
        );
        *at += 30_000 + duration;
    } else {
        *at += 250_000;
        events.push(TimedAction {
            t_us: *at,
            action: Action::Move { point: picked },
        });
    }
    Ok(picked)
}
