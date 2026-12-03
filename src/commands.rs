use crate::{
    model::{Layout, Point, Rect},
    planner::{self, Action, Recipe},
    scheduler, storage,
    timeline::{EventKind, PlanFile, Timeline},
};
use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;
use serde_json::json;
use std::{ffi::OsString, io, path::PathBuf};

const HELP: &str = "Mimetism
  layout OUTPUT.json
  example RECIPE.json
  plan RECIPE.json OUTPUT.json
  inspect PLAN.json [--round N]
  dry-run PLAN.json [--round N] [--report REPORT.json]
  play PLAN.json --window-title TITLE [--round N] [--report REPORT.json]
  [--data-dir DIRECTORY] [--train-mouse]
  profile REQUEST.json [OUTPUT.json] (Windows)
  mcp [--data-dir DIRECTORY] (Windows, mcp feature)
";

pub fn run() -> Option<Result<()>> {
    let mut args = std::env::args_os().skip(1);
    let command = args.next()?;
    let command = command.to_str()?;
    #[cfg(windows)]
    if command == "sdk" {
        return Some(ensure_end(&mut args).and_then(|()| crate::sdk::run()));
    }
    if command == "mcp" {
        #[cfg(all(windows, feature = "mcp"))]
        return Some(crate::mcp::run(args));
        #[cfg(not(all(windows, feature = "mcp")))]
        return Some(Err(anyhow::anyhow!(
            "MCP requires Windows and a build with --features mcp"
        )));
    }
    if !matches!(
        command,
        "layout" | "example" | "plan" | "inspect" | "dry-run" | "play" | "profile" | "--help"
    ) {
        return None;
    }
    #[cfg(windows)]
    crate::platform::player::attach_console();
    Some(execute(command, &mut args))
}

fn execute(command: &str, args: &mut impl Iterator<Item = OsString>) -> Result<()> {
    match command {
        "--help" => {
            ensure_end(args)?;
            use io::Write;
            io::stdout().lock().write_all(HELP.as_bytes())?;
        }
        "layout" => {
            let output = path(args, "layout output file")?;
            ensure_end(args)?;
            write(Some(output), &live_layout()?)?;
        }
        "example" => {
            let output = path(args, "recipe output file")?;
            ensure_end(args)?;
            let layout = live_layout()?;
            let recipe = example(layout);
            planner::plan(&recipe).context("The example does not fit this display")?;
            write(Some(output), &recipe)?;
        }
        "profile" => {
            #[cfg(windows)]
            {
                let input = path(args, "profile request JSON file")?;
                let output = args.next().map(PathBuf::from);
                ensure_end(args)?;
                let request: crate::profile_store::ProfileRequest = storage::read_json(&input)?;
                write(output, &request.run()?)?;
            }
            #[cfg(not(windows))]
            bail!("Profile training and exchange require Windows");
        }
        "plan" => {
            let input = path(args, "recipe file")?;
            let output = path(args, "plan output file")?;
            ensure_end(args)?;
            let recipe = storage::read_json::<Recipe>(&input)?;
            write(Some(output), &planner::plan(&recipe)?)?;
        }
        "inspect" | "dry-run" | "play" => {
            let input = path(args, "plan or plan bundle")?;
            let options = Options::parse(args, command)?;
            let file = storage::read_json::<PlanFile>(&input)?;
            if command == "inspect" {
                let summaries = file
                    .select(options.round)?
                    .iter()
                    .map(inspect)
                    .collect::<Result<Vec<_>>>()?;
                return write(None, &summaries);
            }
            let plan = file.select_one(options.round)?;
            let report = if let Some(title) = options.title {
                native_play(plan, &title)?
            } else {
                scheduler::dry_run(plan)?
            };
            write(options.report, &report)?;
            ensure!(
                report.status == scheduler::Status::Completed,
                "Playback ended with status {:?}{}",
                report.status,
                report
                    .error
                    .as_ref()
                    .map_or_else(String::new, |error| format!(". {error}"))
            );
        }
        _ => unreachable!(),
    }
    Ok(())
}

#[derive(Default)]
struct Options {
    round: Option<usize>,
    title: Option<String>,
    report: Option<PathBuf>,
}

impl Options {
    fn parse(args: &mut impl Iterator<Item = OsString>, command: &str) -> Result<Self> {
        let mut options = Self::default();
        while let Some(flag) = args.next() {
            match flag.to_str() {
                Some("--round") if options.round.is_none() => {
                    let round: usize = argument(args, "round number")?.parse()?;
                    ensure!(round > 0, "Round numbers start at one");
                    options.round = Some(round);
                }
                Some("--window-title") if command == "play" && options.title.is_none() => {
                    options.title = Some(argument(args, "target window title")?);
                }
                Some("--report") if command != "inspect" && options.report.is_none() => {
                    options.report = Some(path(args, "report output file")?);
                }
                _ => bail!("Unexpected argument {flag:?}. Run --help for syntax."),
            }
        }
        ensure!(
            command != "play" || options.title.is_some(),
            "Supply --window-title TITLE for Windows playback"
        );
        Ok(options)
    }
}

fn ensure_end(args: &mut impl Iterator<Item = OsString>) -> Result<()> {
    ensure!(
        args.next().is_none(),
        "Unexpected arguments. Run --help for syntax."
    );
    Ok(())
}

fn path(args: &mut impl Iterator<Item = OsString>, label: &str) -> Result<PathBuf> {
    Ok(args
        .next()
        .with_context(|| format!("Supply the {label}"))?
        .into())
}

fn argument(args: &mut impl Iterator<Item = OsString>, label: &str) -> Result<String> {
    args.next()
        .with_context(|| format!("Supply the {label}"))?
        .into_string()
        .map_err(|_| anyhow::anyhow!("The {label} must be valid Unicode"))
}

fn write(output: Option<PathBuf>, value: &impl Serialize) -> Result<()> {
    use io::Write;
    if let Some(path) = output {
        storage::write_json(&path, value)
    } else {
        let mut stdout = io::stdout().lock();
        serde_json::to_writer_pretty(&mut stdout, value)?;
        writeln!(stdout)?;
        Ok(())
    }
}

pub(crate) fn inspect(plan: &Timeline) -> Result<serde_json::Value> {
    plan.validate()?;
    let mut mouse = 0;
    let mut keyboard = 0;
    let mut touch = 0;
    for event in &plan.events {
        match event.kind {
            EventKind::Key { .. } => keyboard += 1,
            EventKind::TouchFrame { .. } => touch += 1,
            _ => mouse += 1,
        }
    }
    Ok(json!({
        "schema_version": plan.schema_version,
        "generator": plan.generator,
        "seed": plan.seed,
        "duration_us": plan.duration_us(),
        "display_count": plan.layout.as_ref().map(|layout| layout.displays.len()),
        "mouse_events": mouse,
        "keyboard_events": keyboard,
        "touch_frames": touch,
    }))
}

pub(crate) fn example(layout: Layout) -> Recipe {
    let display = layout
        .displays
        .iter()
        .find(|display| display.primary)
        .unwrap_or(&layout.displays[0]);
    let center = display.bounds.center();
    let span = (display.bounds.width().min(display.bounds.height()) / 10).clamp(8, 120);
    Recipe {
        seed: 42,
        mouse_start: Some(Point {
            x: center.x - span * 2,
            y: center.y + span,
        }),
        actions: vec![
            Action::Click {
                target: Rect::centered(center, span, span / 2),
                button: Default::default(),
                count: 1,
                hold_ms: None,
                follow: planner::Follow::Settle,
            },
            Action::Wait { ms: 150 },
            Action::TypeText {
                text: "Mimetism".into(),
                mistakes: None,
                keyboard_layout: None,
                language: None,
                mistake_characters: None,
                correction: Some(planner::Correction {
                    after_chars: 6,
                    wrong_ascii: "pl".into(),
                    pause_ms: Some(300),
                }),
            },
            Action::TwoFinger {
                center,
                translation: Point { x: 0, y: span / 2 },
                span_px: span as u32,
                scale: 1.4,
                degrees: 20.0,
                duration_ms: 420,
            },
        ],
        layout: Some(layout),
    }
}

#[cfg(windows)]
fn live_layout() -> Result<Layout> {
    crate::platform::player::live_layout()
}

#[cfg(windows)]
fn native_play(plan: &Timeline, title: &str) -> Result<scheduler::Report> {
    crate::platform::player::play(plan, title)
}

#[cfg(not(windows))]
fn live_layout() -> Result<Layout> {
    bail!("Windows is required to read the live layout")
}

#[cfg(not(windows))]
fn native_play(_: &Timeline, _: &str) -> Result<scheduler::Report> {
    bail!("Windows is required for native playback")
}
