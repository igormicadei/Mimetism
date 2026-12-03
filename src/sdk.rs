use crate::{
    commands,
    model::{Condition, Layout, MouseButton, Options, Point, Rect, Status, Task},
    planner::{self, Recipe},
    platform::{player, replay},
    profile_store::ProfileRequest,
    scheduler,
    storage::{self, Collection},
    timeline::{self, PlanFile, Timeline},
    training::{Audit, ListGeometry, PlanContext, Profile, ValidationReport},
};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json, to_value};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

const PROTOCOL_VERSION: u32 = 1;

#[derive(Deserialize)]
struct Request {
    protocol_version: u32,
    #[serde(flatten)]
    action: Action,
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Action {
    #[cfg(feature = "mcp")]
    LaunchApp {
        data_dir: Option<PathBuf>,
    },
    Profile {
        request: ProfileRequest,
        data_dir: Option<PathBuf>,
    },
    Layout,
    CursorPosition,
    ExampleRecipe,
    Plan {
        recipe: Recipe,
    },
    LoadPlan {
        path: PathBuf,
    },
    SavePlan {
        plan: PlanFile,
        path: PathBuf,
    },
    Inspect {
        plan: PlanSource,
        /// One-based round number when the plan is a bundle.
        #[cfg_attr(feature = "mcp", schemars(range(min = 1)))]
        round: Option<usize>,
    },
    DryRun {
        plan: PlanSource,
        /// One-based round number when the plan is a bundle.
        #[cfg_attr(feature = "mcp", schemars(range(min = 1)))]
        round: Option<usize>,
    },
    Play {
        plan: PlanSource,
        /// One-based round number when the plan is a bundle.
        #[cfg_attr(feature = "mcp", schemars(range(min = 1)))]
        round: Option<usize>,
        /// Exact title of the target window. The window must be visible and in the foreground.
        window_title: String,
    },
    ListCollections {
        data_dir: Option<PathBuf>,
    },
    CreateCollection {
        data_dir: Option<PathBuf>,
        name: String,
        options: Options,
    },
    Collection {
        data_dir: Option<PathBuf>,
        collection_id: String,
    },
    ExportCollection {
        data_dir: Option<PathBuf>,
        collection_id: String,
        path: PathBuf,
    },
    TrainMouse {
        data_dir: Option<PathBuf>,
        collection_id: String,
    },
    MouseModel {
        data_dir: Option<PathBuf>,
        model: ModelSource,
        layout: Option<Layout>,
    },
    PlanMouse {
        data_dir: Option<PathBuf>,
        model: ModelSource,
        target: MouseTarget,
    },
    ValidateMouse {
        data_dir: Option<PathBuf>,
        model: ModelSource,
        layout: Option<Layout>,
        /// Number of simulated rounds. Defaults to five.
        #[cfg_attr(feature = "mcp", schemars(range(min = 1, max = 50)))]
        rounds: Option<usize>,
        seed: Option<u64>,
    },
    SavedInferencePlans {
        data_dir: Option<PathBuf>,
        collection_id: String,
        layout: Option<Layout>,
    },
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Deserialize)]
#[serde(untagged)]
enum PlanSource {
    File(PathBuf),
    Inline(PlanFile),
}

impl PlanSource {
    fn read(self) -> Result<PlanFile> {
        match self {
            Self::File(path) => storage::read_json(&path),
            Self::Inline(plan) => Ok(plan),
        }
    }
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum ModelSource {
    Collection { collection_id: String },
    File { path: PathBuf },
}

impl ModelSource {
    fn read(self, data_dir: Option<PathBuf>) -> Result<Profile> {
        match self {
            Self::Collection { collection_id } => {
                let path = collection_path(data_dir, &collection_id)?;
                read_collection_model(&path, &collection_id)
            }
            Self::File { path } => Profile::load_file(&path),
        }
    }
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MouseTarget {
    /// Recorded display snapshot. Omit to use the current Windows layout.
    layout: Option<Layout>,
    #[cfg_attr(feature = "mcp", schemars(schema_with = "mouse_task_schema"))]
    task: Task,
    start: Point,
    target: Rect,
    seed: u64,
    #[serde(default)]
    button: MouseButton,
    /// Required for drag and located on the starting display.
    drag_source: Option<Rect>,
    /// Required for scroll. The target rectangle is the visible list area.
    list: Option<ScrollList>,
    hold_us: Option<u64>,
    follow_us: Option<u64>,
    double_click_us: Option<u64>,
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScrollList {
    row_px: i32,
    max_offset_px: f64,
    /// Zero-based item index.
    item: usize,
}

#[cfg(feature = "mcp")]
fn mouse_task_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    let tasks: Vec<_> = Task::ALL.into_iter().filter(|task| task.mouse()).collect();
    schemars::json_schema!({"type": "string", "enum": tasks})
}

pub fn run() -> Result<()> {
    let mut input = BufReader::new(io::stdin());
    let mut line = String::new();
    let response = (|| {
        input.read_line(&mut line)?;
        let request: Request = serde_json::from_str(&line).context("Invalid SDK request")?;
        ensure!(
            request.protocol_version == PROTOCOL_VERSION,
            "Unsupported SDK protocol version"
        );
        if !matches!(request.action, Action::Play { .. }) {
            return execute(request.action, || false);
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        let signal = Arc::clone(&cancelled);
        // Closing the request pipe cancels even if the client process exits unexpectedly.
        thread::spawn(move || {
            let _ = input.read(&mut [0]);
            signal.store(true, Ordering::Release);
        });
        execute(request.action, || cancelled.load(Ordering::Acquire))
    })();
    let response = match response {
        Ok(value) => json!({"protocol_version": PROTOCOL_VERSION, "ok": true, "result": value}),
        Err(error) => {
            json!({"protocol_version": PROTOCOL_VERSION, "ok": false, "error": format!("{error:#}")})
        }
    };
    let mut output = io::stdout().lock();
    serde_json::to_writer(&mut output, &response)?;
    writeln!(output)?;
    output.flush()?;
    Ok(())
}

#[cfg(feature = "mcp")]
pub(crate) fn action_schema() -> schemars::Schema {
    schemars::schema_for!(Action)
}

#[cfg(feature = "mcp")]
pub(crate) fn execute_tool(arguments: Value, cancelled: impl Fn() -> bool) -> Result<Value> {
    let action = serde_json::from_value(arguments).context("Invalid Mimetism tool arguments")?;
    execute(action, cancelled)
}

fn execute(action: Action, cancelled: impl Fn() -> bool) -> Result<Value> {
    Ok(match action {
        #[cfg(feature = "mcp")]
        Action::LaunchApp { data_dir } => {
            use std::process::{Command, Stdio};
            let mut command = Command::new(std::env::current_exe()?);
            if let Some(directory) = data_dir {
                command.arg("--data-dir").arg(directory);
            }
            let child = command
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .context("Could not launch the Mimetism workspace")?;
            json!({"pid": child.id()})
        }
        Action::Profile {
            mut request,
            data_dir,
        } => {
            if let Some(directory) = data_dir {
                request.default_data_dir(directory);
            }
            request.run()?
        }
        Action::Layout => to_value(player::live_layout()?)?,
        Action::CursorPosition => to_value(player::current_cursor()?)?,
        Action::ExampleRecipe => {
            let recipe = commands::example(player::live_layout()?);
            planner::plan(&recipe).context("The example does not fit this display")?;
            to_value(recipe)?
        }
        Action::Plan { recipe } => to_value(planner::plan(&recipe)?)?,
        Action::LoadPlan { path } => to_value(checked_plan(storage::read_json(&path)?)?)?,
        Action::SavePlan { plan, path } => {
            storage::write_json(&path, &checked_plan(plan)?)?;
            Value::Null
        }
        Action::Inspect { plan, round } => to_value(
            plan.read()?
                .select(round)?
                .iter()
                .map(commands::inspect)
                .collect::<Result<Vec<_>>>()?,
        )?,
        Action::DryRun { plan, round } => {
            to_value(scheduler::dry_run(plan.read()?.select_one(round)?)?)?
        }
        Action::Play {
            plan,
            round,
            window_title,
        } => {
            let plan = plan.read()?;
            let selected = plan.select_one(round)?;
            to_value(player::play_controlled(selected, &window_title, cancelled)?)?
        }
        Action::ListCollections { data_dir } => to_value(storage::list(&root(data_dir)?)?)?,
        Action::CreateCollection {
            data_dir,
            name,
            options,
        } => {
            ensure!(!name.trim().is_empty(), "Supply a collection name");
            ensure!(
                !options.tasks.is_empty(),
                "Choose at least one collection task"
            );
            let (root, _lock) = storage::open_root(data_dir)?;
            to_value(Collection::create(&root, name, options)?.manifest)?
        }
        Action::Collection {
            data_dir,
            collection_id,
        } => {
            let collection = Collection::open(&root(data_dir)?, &collection_id)?;
            let usable = collection
                .summaries
                .iter()
                .filter(|round| round.usable())
                .count();
            let recognized = collection
                .summaries
                .iter()
                .filter(|round| round.usable() && round.status == Status::Recognized)
                .count();
            json!({
                "manifest": collection.manifest,
                "sessions": collection.sessions,
                "rounds": collection.summaries.len(),
                "usable": usable,
                "recognized": recognized,
                "mouse_audit": Audit::from_collection(&collection),
                "warnings": collection.warnings,
            })
        }
        Action::ExportCollection {
            data_dir,
            collection_id,
            path,
        } => {
            Collection::open(&root(data_dir)?, &collection_id)?.export(&path)?;
            Value::Null
        }
        Action::TrainMouse {
            data_dir,
            collection_id,
        } => {
            let (root, _lock) = storage::open_root(data_dir)?;
            let collection = Collection::open(&root, &collection_id)?;
            let profile = Profile::train(&collection)?;
            profile.save(&collection.path)?;
            model_info(&profile, None)
        }
        Action::MouseModel {
            data_dir,
            model,
            layout,
        } => {
            if let Some(layout) = &layout {
                timeline::validate_layout(layout)?;
            }
            model_info(&model.read(data_dir)?, layout.as_ref())
        }
        Action::PlanMouse {
            data_dir,
            model,
            target,
        } => to_value(mouse_plan(&model.read(data_dir)?, target)?)?,
        Action::ValidateMouse {
            data_dir,
            model,
            layout,
            rounds,
            seed,
        } => {
            let rounds = rounds.unwrap_or(replay::UI_ROUNDS);
            ensure!(
                (1..=50).contains(&rounds),
                "Choose between 1 and 50 validation rounds"
            );
            let layout = resolve_layout(layout)?;
            ensure!(
                layout
                    .displays
                    .iter()
                    .all(|display| display.bounds.width() >= 64 && display.bounds.height() >= 64),
                "Validation displays must be at least 64 by 64 physical pixels"
            );
            let profile = model.read(data_dir)?;
            let report = replay::validate_seeded(
                &profile,
                &layout,
                rounds,
                seed.unwrap_or(replay::VALIDATION_SEED),
            )?;
            let plans = report.plan_file(&profile, Some(&layout))?;
            let outcomes: Vec<_> = report
                .results
                .iter()
                .map(|result| {
                    json!({
                        "condition": result.plan.condition,
                        "recognized": result.recognized,
                        "outcome": result.outcome,
                        "applied_events": result.applied_events,
                        "elapsed_us": result.elapsed_us,
                    })
                })
                .collect();
            json!({
                "trained_unix_ms": report.trained_unix_ms,
                "layout_key": report.layout_key,
                "rounds": outcomes,
                "bundle": plans,
            })
        }
        Action::SavedInferencePlans {
            data_dir,
            collection_id,
            layout,
        } => {
            let path = collection_path(data_dir, &collection_id)?;
            let profile = read_collection_model(&path, &collection_id)?;
            let report: ValidationReport = storage::read_json(&path.join(replay::VALIDATION_FILE))?;
            let layout = layout.or_else(|| {
                report
                    .layout
                    .is_none()
                    .then(player::live_layout)
                    .and_then(Result::ok)
            });
            to_value(report.plan_file(&profile, layout.as_ref())?)?
        }
    })
}

fn root(data_dir: Option<PathBuf>) -> Result<PathBuf> {
    data_dir.map_or_else(storage::root, Ok)
}

fn collection_path(data_dir: Option<PathBuf>, collection_id: &str) -> Result<PathBuf> {
    ensure!(
        uuid::Uuid::parse_str(collection_id).is_ok(),
        "Invalid collection identifier"
    );
    Ok(root(data_dir)?.join(collection_id))
}

fn read_collection_model(path: &Path, collection_id: &str) -> Result<Profile> {
    let profile = Profile::load(path)?;
    ensure!(
        profile.collection_id == collection_id,
        "The saved model belongs to a different collection"
    );
    Ok(profile)
}

fn model_info(profile: &Profile, layout: Option<&Layout>) -> Value {
    json!({
        "model_version": profile.model_version,
        "algorithm": profile.algorithm,
        "collection_id": profile.collection_id,
        "trained_unix_ms": profile.trained_unix_ms,
        "audit": profile.audit,
        "holdout": profile.holdout,
        "layouts": profile.layouts(),
        "conditions": layout.map(|value| profile.conditions(value)),
    })
}

fn checked_plan(plan: PlanFile) -> Result<PlanFile> {
    for timeline in plan.plans()? {
        timeline.validate()?;
    }
    Ok(plan)
}

fn resolve_layout(layout: Option<Layout>) -> Result<Layout> {
    let layout = layout.map_or_else(player::live_layout, Ok)?;
    timeline::validate_layout(&layout)?;
    Ok(layout)
}

fn rect_display(layout: &Layout, rect: Rect) -> Result<usize> {
    ensure!(
        rect.left < rect.right && rect.top < rect.bottom,
        "Expected a non-empty rectangle"
    );
    let start = Point {
        x: rect.left,
        y: rect.top,
    };
    let end = Point {
        x: rect.right - 1,
        y: rect.bottom - 1,
    };
    layout
        .displays
        .iter()
        .position(|display| display.bounds.contains(start) && display.bounds.contains(end))
        .context("A rectangle must fit within a single display")
}

fn mouse_plan(profile: &Profile, request: MouseTarget) -> Result<Timeline> {
    let layout = resolve_layout(request.layout)?;
    let from = layout
        .display_at(request.start)
        .context("The mouse start is outside the displays")?;
    let to = rect_display(&layout, request.target)?;
    let task = request.task;
    ensure!(task.mouse(), "Choose a fitted mouse task");
    ensure!(
        (task == Task::Drag) == request.drag_source.is_some(),
        "Supply drag_source for a drag task"
    );
    if let Some(source) = request.drag_source {
        ensure!(
            rect_display(&layout, source)? == from,
            "The drag source must be on the mouse starting display"
        );
    }
    let scroll = matches!(task, Task::ScrollVertical | Task::ScrollHorizontal);
    ensure!(
        scroll == request.list.is_some(),
        "Supply list geometry for a scroll task"
    );
    let list = request
        .list
        .map(|list| {
            ensure!(
                list.row_px > 0 && list.max_offset_px.is_finite() && list.max_offset_px >= 0.0,
                "Invalid scroll list geometry"
            );
            Ok::<_, anyhow::Error>(ListGeometry {
                bounds: request.target,
                row_px: list.row_px,
                max_offset_px: list.max_offset_px,
                item: list.item,
            })
        })
        .transpose()?;
    let hold_us = request.hold_us.unwrap_or(850_000);
    let follow_us = request.follow_us.unwrap_or(1_000_000);
    let double_click_us = request.double_click_us.unwrap_or(500_000);
    ensure!(
        hold_us <= 10_000_000 && follow_us <= 10_000_000,
        "Hold and follow durations must be at most 10 seconds"
    );
    ensure!(
        (75_000..=5_000_000).contains(&double_click_us),
        "Double-click interval must be 75 to 5000 ms"
    );
    let context = PlanContext {
        layout: &layout,
        condition: Condition { task, from, to },
        target: request.target,
        button: request.button,
        start: request.start,
        drag_source: request.drag_source,
        list,
        hold_us,
        follow_us,
        double_click_us,
    };
    profile
        .plan(context, request.seed)?
        .timeline(profile, &layout)
}
