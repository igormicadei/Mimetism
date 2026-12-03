# Mimetism

## From recorded input to a repeatable plan

Mimetism is a Windows workspace and library for generating human-paced mouse, keyboard, and touchscreen input. Capture your own interaction patterns in the desktop app, fit a mouse profile, or start from a seeded baseline recipe. A plan is an ordered JSON timeline you can inspect, simulate, save, or play in a Windows test window.

![Collect data dashboard with exercises, training setup and progress](../assets/collect.png)

A saved collection in the Windows workspace. The screenshots in these guides use a synthetic demo collection.

[Generate your first plan](quickstart.md)

[Capture your own samples](walkthroughs.md)

[Download and train a personal profile](profiles.md)

## Choose an entry point

| Entry point | Use it for |
| --- | --- |
| Windows app | Capture, coverage, training, and animated inference tests. |
| CLI | File-based planning, inspection, dry runs, playback, and headless mouse training. |
| Python / Node.js | Application workflows, model and collection operations, and typed recipes. |
| Rust | In-process baseline planning, timeline validation, and custom scheduling backends. |
| MCP | Expose capture, planning, simulation, and playback tools to a local agent host. |

[Install the MCP server](mcp.md)

## Sources

- README.md
- src/lib.rs
- src/platform/mod.rs
- src/sdk.rs

