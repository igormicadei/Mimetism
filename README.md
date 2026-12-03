# Mimetism

Mimetism is a native Windows game for collecting mouse, keyboard and touchscreen training data. Each collection level has 20 challenges, with a break between levels. Complete rounds at your usual pace. Level progress follows usable samples.

## Play

Run the Windows executable or build it with Rust and the Windows MSVC toolchain.

```powershell
cargo build --release --locked
.\target\release\mimetism.exe
```

Use the sidebar to switch between **Collect data**, **Train model** and **Inference tests**. The collection picker and full-screen control are shared across the workspace.

1. In **Collect data**, select **New collection**, choose **Single display**, **Multiple displays** or **Both**, and select the exercises and displays you want. Click a row in either list to toggle it.
2. Use **Practice** for a few uncounted rounds or **Start level** to collect samples. The game chooses new rounds based on coverage and mixes exercises where possible.
3. Press **Esc** or select **Pause** during play to return to the collection. Choose **Save and exit** to close the app. Reopen it and select **Resume collection** to continue.
4. Use **Coverage** to see missing edge, corner and cross-display rounds. The game offers **Finish** when the selected layouts and tasks have enough usable trials for initial calibration. You can continue collecting after that.

Use **Full screen** or **F11** on the setup screen to switch its window mode. Rounds fill each participating display. During mouse rounds, look beside the start marker, target, or drop zone for the action to perform.

Use an extended Windows desktop for cross-display rounds. Each participating exercise uses physical desktop coordinates and each display's own scale. If you select **Both**, collect in the other Windows display mode on a later session. A new resolution, arrangement or scale starts its own coverage. Touch tasks appear when the mapped digitizer supports the requested contacts. Horizontal wheel and optional edge or three-finger tasks can be selected when the hardware and Windows expose them.

## Data

New installations use `%LOCALAPPDATA%\Mimetism\Collections`. Mimetism opens existing collections from `%LOCALAPPDATA%\HumanInteraction\Collections` when that is the only collection folder. Set `--data-dir` in the game or the SDK's data-directory option to choose a specific folder. **Data folder** opens the collection on disk, **Export** writes a single JSON Lines file, and **Delete** removes the selected local collection after confirmation.

A collection contains its configuration, capture session manifests and individual trial files. Each session records the Windows display layout, input settings and high-resolution clock origin. The trial header includes the cue timestamp, expected task, final outcome and capture quality. The following records contain mouse reports, cursor positions, keyboard scan codes, text edits, grouped touch contacts and relevant game state. Timestamps are in microseconds relative to the session clock. Display cue timing is measured at paint submission. Touch events include the original Windows timing when available.

The game records only during exercise rounds in its own windows. Practice rounds are kept in memory. Completed rounds are committed to disk before the coverage count changes. Interrupted rounds are retained with their status and excluded from usable counts.

## Train and validate a mouse model

Select a saved collection and open **Train model**. **Train mouse model** checks the recorded event streams, fits timing and motion from successful exercises, and saves `mouse-model.json` in that collection. The statistical trainer runs on the CPU. The model uses Fitts' law for movement timing and adapts recorded paths, button intervals, scroll bursts and movement after clicking to targets in a fitted display layout.

With two or more sessions, the trainer evaluates timing against the latest recorded session using the earlier sessions for the fit. The timing panel shows the mean absolute error for the scored approaches. The game fits the saved profile with all usable successful samples after evaluation.

Open **Inference tests** and choose **Run 5 tests** to watch the model complete new exercises in the collection arena. The turquoise marker shows the simulated cursor. The adapter applies timed events to the game's scoring rules, saves its event plans in `mouse-validation.json` and returns to the test results in the same workspace. Validation stays out of the human sample counts.

Choose **Export plans…** to save the latest run as a JSON bundle. Each round keeps its own timeline, seed, model version and display snapshot. Run the tests again if a legacy report is missing its original layout.

To fit the most recent collection and run a seeded validation batch without opening the window, use the following command. You can include `--data-dir` to select a different collection root.

```powershell
Start-Process -FilePath '.\target\release\mimetism.exe' -ArgumentList '--train-mouse' -Wait -WindowStyle Hidden
```

## Generate and inspect plans

The same executable can generate a repeatable baseline from a JSON recipe without a collection or fitted model. Use `example` to create an editable recipe for the current primary display. The command line starts in the current directory.

```powershell
$app = '.\target\release\mimetism.exe'
& $app example recipe.json | Out-Host
& $app plan recipe.json plan.json | Out-Host
& $app inspect plan.json | Out-Host
& $app dry-run plan.json --report dry-run.json | Out-Host
```

`inspect` summarizes input types and duration for each plan. `dry-run` checks and schedules events against a virtual clock with no desktop input. Pass `--round N` to select a one-based round from an exported bundle. For a custom display layout, use `layout layout.json` and put the resulting object in the recipe's `layout` field. Coordinates are signed physical desktop pixels.

Recipes support these actions in any fixed order.

| Input | Recipe actions |
| --- | --- |
| Mouse | `mouse_move`, `click` (single, double or held), `mouse_drag`, `mouse_button` and `scroll`. Set `mouse_start` for position-based actions. Set a click's `follow` mode to `settle` for a small drift or `park` with a target rectangle. |
| Keyboard | `type_text`, `key_tap`, `key_press` and `chord`. Text uses Unicode input. Physical keys use `{"mode":"scan","code":30,"extended":false}` with Windows scan codes. Set `mistakes` on a `type_text` action to choose automatic corrections or clean typing. |
| Touch | `touch_tap` (single, double or held), `touch_stroke` for drags and swipes, and `two_finger` for pinch, spread, rotation and pan. Set `scale` below or above one and `degrees` clockwise from the initial horizontal span. Each gesture stays within one display. |
| Sequence | Order actions in the `actions` array and insert `wait` actions for pauses between them. |

Each timeline event has `t_us` relative to the plan start and a zero-based `seq` for ties. A touch frame contains all active and ending contacts. The Rust library exposes the timeline, planner, validator and scheduler for custom sequences.

### Typing mistakes

The `type_text` action varies reaction time, key holds, spacing between characters and pauses at word boundaries in both modes.

| Setting | Behavior |
| --- | --- |
| `"mistakes": false` | Types the requested text directly, even if the action also specifies a scripted `correction`. |
| `"mistakes": true` | Allows occasional slips and repairs. A supplied `correction` selects a scripted error in place of the automatic ones. |
| Omitted | Types directly by default. An existing recipe with a `correction` still uses that script. |

The optional settings apply to the same `type_text` action.

| Option | Values and behavior |
| --- | --- |
| `keyboard_layout` | `"us"` (default), `"abnt2"` or `"azerty"` for the legacy French layout. Key positions constrain nearby-key mistakes. The same key can produce a different character if Shift is missed or held too long, for example `=` for `+`. |
| `mistake_characters` | `"any"` (default), `"letters"` or `"numbers"`. The filter limits where automatic errors can occur and what they may insert. Numbers means ASCII digits `0` through `9` and suits digits-only fields. Scripted wrong characters must also pass the filter. |
| `language` | `"en"`, `"pt-BR"` or `"fr"` enables a small list of close words, such as `from` and `form`. Omit it to use key slips and omissions alone. |

```json
{
  "seed": 7,
  "actions": [
    {
      "action": "type_text",
      "text": "734900182674509123",
      "mistakes": true,
      "keyboard_layout": "abnt2",
      "mistake_characters": "numbers"
    }
  ]
}
```

The planner can press an adjacent key in place of the intended key or overlap both presses. It can also skip letters or digits, or type an alternate word from the selected language list. It may type a few more characters before starting a repair. The added pause is 140–380 ms for key slips, 260–650 ms for omissions and 380–900 ms for word substitutions. Elapsed time to repair also includes any continued typing.

The seed determines which mistakes occur. The baseline samples repairs in runs of common Latin letters, runs of ASCII digits and supported individual symbols. A short entry may have no mistakes for its seed. To see the English word substitution example, use seed `30` with text `schedule`, `"mistakes": true` and `"language": "en"`. It briefly types `calendar` and repairs it to `schedule`. The repair restores the intended text at the insertion point in a field that accepts Unicode input and Backspace.

For a specific test, supply `"correction": {"after_chars": 4, "wrong_ascii": "zx", "pause_ms": 350}`. The position counts Unicode code points from the start of the requested text. The planner types the wrong characters at that position, waits, erases them and resumes. Scripts accept one to twelve printable ASCII characters without spaces.

## Play a plan in a Windows test window

Prepare a test window with controls at the plan's coordinates. Start playback with its exact title in double quotes and focus the target window within 12 seconds. A plan that uses physical coordinates requires a matching live display layout. The window should run at the same integrity level as Mimetism.

```powershell
& $app play plan.json --window-title "My test window" --report playback.json | Out-Host
```

For a bundle, add `--round N`. Playback sends Windows mouse, keyboard and touch input. Switch focus away to stop playback, or press Ctrl+C in the attached console. The report lists planned, attempted and finished times for each dispatch and the result of any cleanup releases. Use the target window's own state or event logs to verify what its controls did.

## Python and TypeScript SDKs

Install the built package from another project on Windows x64. Both packages include the native runtime and use the same recipe, timeline, collection and model files as the desktop app.

```powershell
python -m pip install C:\path\to\Mimetism\dist\mimetism-0.2.0-py3-none-win_amd64.whl
npm install C:\path\to\Mimetism\dist\mimetism-0.2.0.tgz
```

Python requires 3.11 or later. The TypeScript package includes JavaScript and type declarations for Node.js 22 or later.

```python
from mimetism import Mimetism

client = Mimetism()
plan = client.plan({
    "seed": 42,
    "actions": [{"action": "type_text", "text": "Olá!", "mistakes": False}],
})
report = client.dry_run(plan)
```

```typescript
import { Mimetism } from "mimetism";

const client = new Mimetism();
const plan = await client.plan({
  seed: 42,
  actions: [{ action: "type_text", text: "Olá!", mistakes: false }],
});
const report = await client.dryRun(plan);
```

Each SDK can launch the capture app and create, list, inspect or export collections. It can fit a selected collection, run seeded validation, load saved inference plans and generate a fitted mouse timeline for a caller-supplied target. Supply a collection ID or the path to a standalone `mouse-model.json`. For fitted planning, specify the exercise, seed, start point and target rectangle in physical desktop pixels. A drag also takes a source rectangle. A scroll uses the target rectangle as the visible list bounds and takes the row size, maximum offset and zero-based item index.

Close any Mimetism window using the same data folder before calling the SDK to create a collection or write a fitted model.

Use the saved layout or a matching live display layout for fitted planning and validation. Mouse planning uses the recorded fit for that layout and exercise. Keyboard and touch use seeded baseline behavior. Timelines can be saved, loaded, inspected, simulated or played in a named foreground window. Windows playback supports cooperative cancellation through a Python `threading.Event` or Node `AbortSignal`.

For the SDK method names and invocation details, see the [Python package](packages/python/README.md) and the [TypeScript package](packages/typescript/README.md).

Build both packages from source on Windows with Rust MSVC, Python and Node.js. The smoke checks install them in temporary projects and use a synthetic collection.

```powershell
python scripts/build_packages.py
python scripts/test_packages.py
```

## Rust tests

```powershell
cargo test --locked
```
