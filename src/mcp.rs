//! Windows stdio entry point for agents using the Mimetism runtime.

use crate::sdk;
use anyhow::{Context, Result, ensure};
use rmcp::{
    ErrorData, RoleServer, ServerHandler, ServiceExt,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorCode,
        Implementation, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
        Tool, ToolAnnotations,
    },
    service::RequestContext,
    transport::stdio,
};
use serde_json::{Map, Value, json};
use std::{
    ffi::OsString,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::sync::Mutex;

const DOCS: &str = "https://igormicadei.github.io/Mimetism/en/mcp.html";
const INSTRUCTIONS: &str = concat!(
    "Mimetism plans timed mouse, keyboard, and touch input for Windows. ",
    "Use plan or plan_mouse for a timeline, inspect for a summary, and dry_run for a virtual-clock check. ",
    "Play sends real input to the visible foreground window with the exact supplied title. ",
    "Coordinates are signed physical desktop pixels. Tool results are wrapped in a result field. ",
    "Relative paths resolve on the computer running this server.",
);

#[derive(Clone, Copy)]
enum Effect {
    Read,
    Create,
    Replace,
    Desktop,
}

impl Effect {
    fn annotations(self) -> ToolAnnotations {
        ToolAnnotations::new()
            .read_only(matches!(self, Self::Read))
            .destructive(matches!(self, Self::Replace | Self::Desktop))
            .open_world(matches!(self, Self::Desktop))
    }
}

const TOOLS: &[(&str, &str, Effect)] = &[
    (
        "layout",
        "Read the current Windows display layout, including physical bounds, DPI, rotation, and touch digitizers. Pass this snapshot to recipes that use coordinates.",
        Effect::Read,
    ),
    (
        "cursor_position",
        "Read the current pointer position as x and y in signed physical desktop pixels.",
        Effect::Read,
    ),
    (
        "example_recipe",
        "Return an editable baseline recipe for the current primary display. Review its geometry before planning or using it in a test window.",
        Effect::Read,
    ),
    (
        "plan",
        "Generate a seeded baseline timeline from a recipe. A timeline contains timestamped events. Set mistakes to false for exact text with variable timing, or true for seeded typing slips and repairs. This tool sends no desktop input.",
        Effect::Read,
    ),
    (
        "inspect",
        "Validate and summarize an inline timeline, bundle, or local JSON file. Omit round to summarize a whole bundle. Round numbers start at one.",
        Effect::Read,
    ),
    (
        "dry_run",
        "Validate and schedule a timeline against a virtual clock. No desktop input is sent. Choose a one-based round when the plan is a multi-round bundle.",
        Effect::Read,
    ),
    (
        "play",
        "Send a timed plan to a visible Windows test window. Supply its exact title and bring it to the foreground within 12 seconds. Coordinate plans require a matching display layout. This sends real input. Changing focus or cancelling stops dispatch and attempts to release held input. Inspect the returned report and the receiving application's state.",
        Effect::Desktop,
    ),
    (
        "load_plan",
        "Read and validate a timeline or plan bundle from a local JSON file.",
        Effect::Read,
    ),
    (
        "save_plan",
        "Validate and write a timeline or bundle to the supplied local path. Replaces an existing file at that path.",
        Effect::Replace,
    ),
    (
        "profile",
        "Train, import, export, inspect, or plan with a personal profile. Use request.action to choose the operation and request.device for mouse, keyboard, or touch. Omitting base on train fits from scratch. Supply base as a file or collection to fine-tune. Import and train replace the selected collection's profile for that device. Use plan_mouse for fitted mouse targets.",
        Effect::Replace,
    ),
    (
        "launch_app",
        "Open the interactive Windows capture, training, and inference workspace. Returns the spawned process ID. A person completes the capture exercises in the workspace.",
        Effect::Create,
    ),
    (
        "list_collections",
        "List collection manifests in the selected Windows data root. Creates that directory if it does not exist.",
        Effect::Create,
    ),
    (
        "create_collection",
        "Create a collection with a name, setup, and selected capture exercises. Use an empty displays object for the default selection. The data root must be available for writing.",
        Effect::Create,
    ),
    (
        "collection",
        "Get a collection's manifest, session layouts, usable and recognized round counts, mouse audit, and recovery warnings using its ID.",
        Effect::Read,
    ),
    (
        "export_collection",
        "Write the selected collection to a JSON Lines file outside its own collection directory. Exports can contain recorded typing and input events. Replaces an existing destination file.",
        Effect::Replace,
    ),
    (
        "train_mouse",
        "Audit a saved collection and fit a CPU mouse profile from successful recorded rounds. Writes or replaces mouse-model.json. Close the app if it is using the same data root.",
        Effect::Replace,
    ),
    (
        "mouse_model",
        "Read a fitted mouse model's metadata, audit, timings, and saved layouts. Provide a layout to get the fitted conditions it can use.",
        Effect::Read,
    ),
    (
        "plan_mouse",
        "Generate a seeded fitted mouse timeline from a saved model and a target in physical pixels. Drag requires drag_source. Scroll requires list geometry. Use a recorded or matching layout.",
        Effect::Read,
    ),
    (
        "validate_mouse",
        "Run 1 to 50 seeded model exercises through the game's internal scoring rules. Returns outcomes and an inline plan bundle without desktop input.",
        Effect::Read,
    ),
    (
        "saved_inference_plans",
        "Load the latest saved inference run as a plan bundle. Pass a matching layout when recovering a legacy report without its own layout.",
        Effect::Read,
    ),
];

struct Mimetism {
    tools: Vec<Tool>,
    data_dir: Option<String>,
    playback: Arc<Mutex<()>>,
    closed: Arc<AtomicBool>,
}

pub fn run(mut arguments: impl Iterator<Item = OsString>) -> Result<()> {
    let data_dir = match arguments.next() {
        None => None,
        Some(flag) if flag == "--data-dir" => {
            let directory = arguments.next().context("Supply a data directory")?;
            ensure!(!directory.is_empty(), "Supply a data directory");
            ensure!(
                arguments.next().is_none(),
                "Usage: mimetism mcp [--data-dir DIRECTORY]"
            );
            Some(
                directory
                    .into_string()
                    .map_err(|_| anyhow::anyhow!("The MCP data directory must be valid Unicode"))?,
            )
        }
        Some(_) => anyhow::bail!("Usage: mimetism mcp [--data-dir DIRECTORY]"),
    };
    let closed = Arc::new(AtomicBool::new(false));
    let server = Mimetism {
        tools: tools()?,
        data_dir,
        playback: Arc::new(Mutex::new(())),
        closed: Arc::clone(&closed),
    };
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?
        .block_on(async move {
            let service = server.serve(stdio()).await?;
            let stopped = service.waiting().await;
            closed.store(true, Ordering::Release);
            stopped?;
            Ok(())
        })
}

impl ServerHandler for Mimetism {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("mimetism", env!("CARGO_PKG_VERSION")))
            .with_instructions(format!("{INSTRUCTIONS} Documentation: {DOCS}"))
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(self.tools.clone()))
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        self.tools.iter().find(|tool| tool.name == name).cloned()
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let tool = self.get_tool(&request.name).ok_or_else(|| {
            ErrorData::new(
                ErrorCode::METHOD_NOT_FOUND,
                format!("Unknown Mimetism tool '{}'", request.name),
                None,
            )
        })?;
        let fields = tool.input_schema["properties"]
            .as_object()
            .expect("generated tool fields");
        let mut arguments = request.arguments.unwrap_or_default();
        if let Some(key) = arguments.keys().find(|key| !fields.contains_key(*key)) {
            return Ok(tool_error(format!("Unknown argument '{key}' for {}", tool.name)).into());
        }
        if fields.contains_key("data_dir")
            && arguments.get("data_dir").is_none_or(Value::is_null)
            && let Some(directory) = &self.data_dir
        {
            arguments.insert("data_dir".into(), json!(directory));
        }
        let playback = if tool.name == "play" {
            match Arc::clone(&self.playback).try_lock_owned() {
                Ok(guard) => Some(guard),
                Err(_) => {
                    return Ok(tool_error("Another playback is running in this server").into());
                }
            }
        } else {
            None
        };
        let request_cancelled = context.ct;
        let closed = Arc::clone(&self.closed);
        let tool_name = tool.name;
        let is_playback = tool_name == "play";
        arguments.insert("op".into(), json!(tool_name));
        let result = tokio::task::spawn_blocking(move || {
            let _playback = playback;
            let cancelled = || request_cancelled.is_cancelled() || closed.load(Ordering::Acquire);
            ensure!(!cancelled(), "Mimetism tool call was cancelled");
            sdk::execute_tool(Value::Object(arguments), cancelled)
        })
        .await;
        let result = match result {
            Ok(Ok(value)) if is_playback && value["status"] == "failed" => {
                CallToolResult::structured_error(json!({"result": value}))
            }
            Ok(Ok(value)) => CallToolResult::structured(json!({"result": value})),
            Ok(Err(error)) => tool_error(format!("{error:#}")),
            Err(error) => tool_error(format!("Mimetism worker failed: {error}")),
        };
        Ok(result.into())
    }
}

fn tool_error(message: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message)])
}

/// Project the tagged SDK request schema into one parameter schema per tool.
/// Retain only the definitions reachable from that tool.
fn tools() -> Result<Vec<Tool>> {
    let schema = sdk::action_schema().to_value();
    let variants = schema["oneOf"]
        .as_array()
        .context("Expected SDK action variants")?;
    let definitions = schema["$defs"]
        .as_object()
        .context("Expected SDK schema definitions")?;
    TOOLS
        .iter()
        .map(|&(name, description, effect)| {
            let variant = variants
                .iter()
                .find(|variant| variant["properties"]["op"]["const"] == name)
                .with_context(|| format!("Missing SDK schema for {name}"))?;
            let mut parameters = variant
                .as_object()
                .context("Expected a tool argument object")?
                .clone();
            parameters["properties"]
                .as_object_mut()
                .context("Missing tool properties")?
                .remove("op");
            parameters["required"]
                .as_array_mut()
                .context("Missing operation discriminator")?
                .retain(|key| key != "op");
            parameters.insert("additionalProperties".into(), Value::Bool(false));
            let mut included = Map::new();
            include_definitions(
                &Value::Object(parameters.clone()),
                definitions,
                &mut included,
            );
            if !included.is_empty() {
                parameters.insert("$defs".into(), Value::Object(included));
            }
            Ok(Tool::new(name, description, parameters).with_annotations(effect.annotations()))
        })
        .collect()
}

fn include_definitions(
    value: &Value,
    definitions: &Map<String, Value>,
    included: &mut Map<String, Value>,
) {
    match value {
        Value::Object(fields) => {
            if let Some(name) = fields
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|reference| reference.strip_prefix("#/$defs/"))
                && !included.contains_key(name)
                && let Some(definition) = definitions.get(name)
            {
                included.insert(name.to_owned(), definition.clone());
                include_definitions(definition, definitions, included);
            }
            fields
                .values()
                .for_each(|child| include_definitions(child, definitions, included));
        }
        Value::Array(items) => items
            .iter()
            .for_each(|item| include_definitions(item, definitions, included)),
        _ => {}
    }
}
