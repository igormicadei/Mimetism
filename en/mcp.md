# MCP server for agents

## Install from GitHub

The Mimetism MCP server uses standard local stdio. It runs in the Windows session of the host application. Tool discovery supplies argument schemas and describes which calls affect files or the desktop.

1. Install current stable Rust with the Windows MSVC toolchain, Visual Studio C++ build tools, and Git.
2. Run the Cargo install command below. This installs an MCP-enabled mimetism.exe into Cargo’s binary directory.
3. Register mimetism mcp in your MCP client. Put Cargo’s binary directory on the client's PATH or give the client the absolute path to mimetism.exe.

Install the MCP-enabled Windows runtime

```powershell
cargo install --locked --git https://github.com/igormicadei/Mimetism.git --branch main --bin mimetism --features mcp
```

For a source checkout, run cargo build --release --locked --features mcp and point your host at target/release/mimetism.exe. If you already installed a build without MCP, use --force with cargo install to replace it.

## Register the server in an MCP client

Choose the command for your terminal client

```powershell
codex mcp add mimetism -- mimetism mcp
claude mcp add --transport stdio mimetism -- mimetism mcp
```

For clients that use an mcpServers configuration

```json
{
  "mcpServers": {
    "mimetism": {
      "command": "mimetism",
      "args": [
        "mcp"
      ]
    }
  }
}
```

For VS Code, add to a user or workspace mcp.json

```json
{
  "servers": {
    "mimetism": {
      "type": "stdio",
      "command": "mimetism",
      "args": [
        "mcp"
      ]
    }
  }
}
```

Reload the client and confirm the server exposes plan, dry_run, and the other Mimetism tools. The standard tool discovery method is tools/list. To select a shared capture directory, append --data-dir and its path after mcp. Tools that accept data_dir can select a different directory for a single call. When omitted, the normal Windows collections folder applies.

[Copy the repository’s generic client configuration](https://github.com/igormicadei/Mimetism/blob/main/integrations/mcp/mcp.json)

## Build and install an MCP Bundle

1. Clone the repository on Windows x64 and install the Rust build requirements and Python 3.11 or later.
2. Run the packaging script from the repository root. It builds the runtime and writes a .mcpb file under dist.
3. Open that archive with an MCP Bundle host, such as Claude Desktop with extension installation enabled. The manifest points the host to its bundled Windows executable.

Build the Windows x64 MCP Bundle

```powershell
python scripts/build_mcp_bundle.py
```

[View the MCP Bundle manifest on GitHub](https://github.com/igormicadei/Mimetism/blob/main/integrations/mcp/manifest.json)

## Generate a dry run

1. Call plan with a seeded recipe. The example below creates timed Unicode typing with mistakes set to false.
2. Read structuredContent.result from the response, or parse the equivalent JSON text block in clients that use text results.
3. Pass that timeline as the plan parameter to dry_run. A completed report contains dispatch and cleanup fields. Use inspect for counts and duration, or save_plan to write it to disk.

MCP tools/call parameters for a baseline keyboard plan

```json
{
  "name": "plan",
  "arguments": {
    "recipe": {
      "seed": 42,
      "actions": [
        {
          "action": "type_text",
          "text": "Hello from Mimetism!",
          "mistakes": false
        }
      ]
    }
  }
}
```

MCP clients using JavaScript number values can represent seeds exactly up to 9007199254740991. Use a saved JSON plan to pass a full-width seed through a file when the host cannot preserve large JSON integers.

[Recipe actions and typing options](advanced.md)

## Tools and effects

| Tools | Behavior |
| --- | --- |
| layout, cursor_position, example_recipe | Read the current display layout, physical pointer position, or a recipe for the primary display. |
| plan, inspect, dry_run | Generate a baseline timeline, summarize a plan, or simulate dispatch with a virtual clock. Use a one-based round number to simulate one plan from a bundle. |
| load_plan, save_plan | Read or write a local JSON timeline or plan bundle. Saving can replace a destination file. |
| launch_app | Open the Windows workspace and return its process ID. Use the app to complete capture exercises. |
| list_collections, create_collection, collection, export_collection | List or create collections, inspect sessions and capture quality, or write an export. Exports can contain recorded input and text edits. |
| train_mouse, mouse_model | Fit a mouse profile from a collection or inspect fitted conditions and holdout statistics. Training can replace mouse-model.json. |
| plan_mouse, validate_mouse, saved_inference_plans | Plan a fitted mouse task, score simulated rounds, or load a saved inference bundle. Model references accept a collection ID or a standalone model file as indicated by each tool. |
| play | Send real mouse, keyboard, or touch input to the named foreground Windows window. Returns a dispatch report. |
| profile | Train fresh or refine a mouse, keyboard, or touch profile. Import, export, inspect, or plan from a compatible file or collection. |

Paths refer to files on the Windows computer running the MCP server. Relative paths use the server process’s working directory. The host receives the runtime’s structured result or an isError tool result with a message. The application’s data directory write lock applies to collection creation and model fitting.

[Shared data shapes for collections, models, and plans](api.md)

[Profile training and exchange](profiles.md)

## Run a plan in a test window

Call play with a timeline or plan file and the exact window_title. Focus the visible test window within 12 seconds. Positional plans use the saved layout and require matching displays. The server runs one live playback at a time. Cancellation, focus loss, and host disconnect stop further dispatch and trigger the runtime’s cleanup releases.

[Playback requirements and report fields](playback.md)

## Verify the integration

Build and smoke-test the MCP Bundle and its stdio tools

```powershell
python tests/test_mcp.py
```

The smoke test uses disposable files and synthetic mouse data. It verifies discovery, seeded plans, collection and model calls, and cancelling a pending play call.

## Sources

- Cargo.toml
- Cargo.lock
- src/commands.rs
- src/mcp.rs
- src/sdk.rs
- integrations/mcp/manifest.json
- integrations/mcp/mcp.json
- scripts/build_mcp_bundle.py
- tests/test_mcp.py

