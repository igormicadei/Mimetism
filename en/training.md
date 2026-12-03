# Fit and test a mouse model

## Train model

1. Select a saved collection and open Train model. Choose Train fresh after recording successful mouse exercises.
2. Review recorded and fitted samples, the mouse path, and timing on held-out data when available. Save more samples for conditions that lack coverage.

![Train model dashboard with sample counts, trajectory and holdout timing](../assets/train.png)

Train model shows the number of fitted samples and the holdout timing errors in milliseconds.

The CPU trainer audits trial streams and fits recognized mouse rounds. The profile estimates approach timing from movement distance and target size, adapts recorded paths and samples timings for press, release, scroll, and post-click motion where captured. It saves mouse-model.json in the collection. It uses statistical fits and templates without CUDA.

When a session split is available the trainer evaluates timing on the latest session using earlier data, then refits with the usable successful rounds. Cue-to-action, movement, and button-hold values are mean absolute errors in milliseconds. Review the number of scored approaches alongside the errors. Layout and exercise coverage determine where the fit can be used.

[Train fresh, import, export, or fine-tune a profile](profiles.md)

## Inference tests

1. With the same collection selected, open Inference tests and choose Run 5 tests once a fitted exercise matches the current display layout.
2. Watch the turquoise marker as the adapter replays timed events inside the game. Review the recognized outcomes and applied actions in the results.
3. Choose Export plans… to save the most recent run as a plan bundle. Run a fresh test if a legacy report lacks its original layout.

![Inference dashboard with the Run 5 tests and Export plans controls](../assets/inference.png)

Run 5 tests is available when a fitted exercise matches the current layout.

The adapter evaluates against the game’s scoring rules and saves mouse-validation.json. It does not send events to other software or contribute to the human sample count. Use desktop playback and the receiving application’s state when you need end-to-end verification.

Train and validate the latest collection without opening the workspace

```powershell
Start-Process -FilePath '.\target\release\mimetism.exe' -ArgumentList '--train-mouse' -Wait -WindowStyle Hidden
```

## Generate a fitted plan from an SDK

Choose one fitted MouseTask for the applicable display condition. Pass a signed physical-pixel start point and target rectangle. Supply drag_source for drag or list with row_px, max_offset_px and a zero-based item for scroll. Pass a saved layout for planning in another environment, or let the runtime use the current Windows layout. The model source can be a collection or a standalone mouse-model.json file.

Replace the model file and target with matching local values

```python
from mimetism import Mimetism

client = Mimetism()
plan = client.plan_mouse(
    {"kind": "file", "path": "mouse-model.json"},
    {
        "task": "point",
        "seed": 42,
        "start": client.cursor_position(),
        "target": {"left": 400, "top": 240, "right": 460, "bottom": 280},
    },
)
client.save_plan(plan, "mouse-plan.json")
```

[See the collection and model method reference](api.md)

## Sources

- src/training.rs
- src/platform/trainer.rs
- src/platform/replay.rs
- src/sdk.rs

