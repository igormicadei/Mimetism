# Mimetism

**Human-paced mouse, keyboard, and touchscreen input for Windows.**

Mimetism turns input recipes into timestamped event plans. Use the Windows workspace to record how you interact, fit personal input profiles, and replay mouse test rounds. Use the CLI, Python, or Node.js SDK to generate, inspect, and play plans from your own projects.

![Mimetism’s Collect data workspace showing exercises, display setup, and saved progress](.documentation/assets/collect.png)

<!-- software-documentation:start -->
## Documentação / Documentation

- [Português (Brasil)](https://igormicadei.github.io/Mimetism/pt-BR/overview.html)
- [English](https://igormicadei.github.io/Mimetism/en/overview.html)
- [Índice para agentes / Agent index](https://igormicadei.github.io/Mimetism/llms.txt)
- [API e cobertura / API and coverage](https://igormicadei.github.io/Mimetism/api.json)
<!-- software-documentation:end -->

## What you can do

| | |
| --- | --- |
| **Collect** | Play 20-round levels for mouse, keyboard, touch, and mixed input. Save a collection and resume later. Track edge, corner, and cross-display coverage. |
| **Fit and validate** | Train and fine-tune mouse, keyboard, and touch profiles. Watch five new mouse exercises in the inference arena. |
| **Generate** | Convert a seeded recipe into a JSON timeline. Combine clicks, drags, scrolling, typing, shortcuts, swipes, and two-finger gestures. |
| **Simulate or play** | Check plans with a virtual clock or send them to a named foreground test window. Export dispatch timing and cleanup results. |

## Download for Windows

Extract the Windows x64 ZIP and open `mimetism.exe`. The portable app includes collection, training, the CLI, and the MCP server. [Latest GitHub release](https://github.com/igormicadei/Mimetism/releases/latest)

## Quickstart

Build on Windows with [Rust and the MSVC toolchain](https://rustup.rs/) and the Visual Studio C++ build tools.

```powershell
cargo build --release --locked
.\target\release\mimetism.exe
```

In the app, choose **New collection** from the **Collection** picker. Select your exercises and display setup, then choose **Practice** or **Start level**. Press **F11** to toggle the workspace’s full-screen mode.

To generate and inspect a plan without collecting data, run these commands from the repository root.

```powershell
$app = '.\target\release\mimetism.exe'
& $app example recipe.json | Out-Host
& $app plan recipe.json plan.json | Out-Host
& $app dry-run plan.json | Out-Host
```

## Personal profiles

1. Select **New collection**, choose mouse, typing, or touch exercises, and start a level to save the new dataset. Select a saved collection to continue it.
2. Open **Train model**. Pick **Mouse**, **Keyboard**, or **Touch** and choose **Train fresh** after three successful rounds.
3. To build on a profile, choose **Import profile**, capture new rounds, and choose **Fine-tune**. **Export profile** writes the fitted model as portable JSON.

Use `mimetism profile request.json result.json` from the CLI, `Mimetism.profile()` from the SDKs, or the `profile` MCP tool. Mouse inference uses the existing `plan_mouse` operation. [Profile guide](https://igormicadei.github.io/Mimetism/en/profiles.html) · [Guia em português](https://igormicadei.github.io/Mimetism/pt-BR/profiles.html)

## Python and TypeScript

Build the Windows x64 packages with `python scripts/build_packages.py`. Both artifacts include the native runtime.

| SDK | Minimum version | Install from the build output |
| --- | --- | --- |
| [Python](packages/python/README.md) | Python 3.11 | `python -m pip install .\dist\mimetism-0.3.0-py3-none-win_amd64.whl` |
| [TypeScript and JavaScript](packages/typescript/README.md) | Node.js 22 | `npm install .\dist\mimetism-0.3.0.tgz` |

<table>
<tr>
<th>Python</th>
<th>TypeScript</th>
</tr>
<tr>
<td>

```python
from mimetism import Mimetism

client = Mimetism()
plan = client.plan({
    "seed": 42,
    "actions": [{
        "action": "type_text",
        "text": "Hello, Mimetism!",
        "mistakes": False,
    }],
})
report = client.dry_run(plan)
```

</td>
<td>

```typescript
import { Mimetism } from "mimetism";

const client = new Mimetism();
const plan = await client.plan({
  seed: 42,
  actions: [{
    action: "type_text",
    text: "Hello, Mimetism!",
    mistakes: false,
  }],
});
const report = await client.dryRun(plan);
```

</td>
</tr>
</table>

Set `mistakes` to `false` for exact text with variable key timing, or `true` for seeded slips and timed corrections. The planner supports US, ABNT2, and legacy French AZERTY layouts, language-specific close-word lists, and letters-only or ASCII-digits-only mistakes.

## MCP server for agents

Install the Windows server from GitHub with the current Rust MSVC toolchain and Visual Studio C++ build tools.

```powershell
cargo install --locked --git https://github.com/igormicadei/Mimetism.git --branch main --bin mimetism --features mcp
```

Register `mimetism mcp` as a local stdio server. In Codex, run `codex mcp add mimetism -- mimetism mcp`. For other clients, start with the [stdio configuration](integrations/mcp/mcp.json).

The server exposes tools for plan generation, dry runs, collections, personal profiles, and playback in a named foreground window. For clients that install MCP Bundles, run `python scripts/build_mcp_bundle.py` to build the Windows x64 bundle from its [manifest](integrations/mcp/manifest.json).

[MCP setup and tool reference](https://igormicadei.github.io/Mimetism/en/mcp.html) · [Servidor MCP em português](https://igormicadei.github.io/Mimetism/pt-BR/mcp.html)

## Status

The app, SDK packages, and desktop playback target Windows. Mouse fitting uses CPU statistics and recorded motion. Keyboard and touch profiles fit timing from captured rounds. Baseline recipes can still run without profiles. SDK packages are built from source and installed from local artifacts. The repository does not yet declare a software license.

For development and verification, run `cargo test --locked` and `python scripts/test_packages.py`. See the design proposal for original goals and planned behavior. [DESIGN.md](DESIGN.md)
