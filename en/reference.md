# CLI and JSON reference

## Commands

| Invocation | Behavior |
| --- | --- |
| mimetism.exe [--data-dir DIRECTORY] | Opens the desktop workspace, optionally with a different data root. |
| mimetism.exe [--data-dir DIRECTORY] --train-mouse | Fits the most recent collection and runs seeded in-game validation without the workspace. |
| mimetism.exe layout OUTPUT.json | Writes the live Windows layout. |
| mimetism.exe example RECIPE.json | Writes an editable example for the primary display. |
| mimetism.exe plan RECIPE.json OUTPUT.json | Writes a validated baseline timeline. |
| mimetism.exe inspect PLAN.json [--round N] | Prints a JSON array of summaries. With no round, a bundle reports all plans. |
| mimetism.exe dry-run PLAN.json [--round N] [--report REPORT.json] | Writes a virtual-clock report to the file or stdout. Select a round from a multi-round bundle. |
| mimetism.exe play PLAN.json --window-title TITLE [--round N] [--report REPORT.json] | Plays one round through native Windows input and emits a dispatch report. |
| mimetism.exe mcp [--data-dir DIRECTORY] | Runs the MCP stdio server on Windows when built with the mcp feature. |
| mimetism.exe --help | Prints command syntax. |
| mimetism.exe profile REQUEST.json [OUTPUT.json] | Runs a JSON profile command such as training, import, export or planning. |

When scripting the GUI-subsystem executable in PowerShell, pipe stdout to Out-Host for commands that should finish before the next command. Use a report file for machine-readable output. The play command returns a failure exit status for a report that did not complete.

[MCP setup and tool reference](mcp.md)

[Profile command examples](profiles.md)

## Timeline and event schema

A timeline contains schema_version (1), generator, seed, events, and optionally layout. The generator is baseline with its version or mouse_model with its version, training timestamp, fitted layout key, and exercise condition. A bundle has bundle_version (1) and a nonempty plans array.

| Event kind | Fields |
| --- | --- |
| mouse_move | point in physical desktop pixels. |
| mouse_button | button and down. |
| mouse_wheel | delta and horizontal. |
| key | key and down. key is {mode:"scan", code, extended?} or {mode:"unicode", unit}. |
| touch_frame | contacts with id, phase and point, plus optional area, pressure, and orientation. Include all active and ending contacts. |

Each event combines its kind and fields with t_us relative to the start and seq for tie order. The capture format is a different JSON Lines stream of round metadata and observed events. Use Export plans from inference to obtain a playable bundle.

## Sources

- src/commands.rs
- src/platform/mod.rs
- src/platform/replay.rs
- src/timeline.rs
- src/storage.rs

