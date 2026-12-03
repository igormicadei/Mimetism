# Quickstart

## Generate a plan with the CLI

1. Build the release executable as described in Installation.
2. Generate a sample recipe for your primary display and edit it if desired.
3. Create a plan, inspect events by device, and run it against the virtual clock.

Start in the Mimetism repository root

```powershell
$app = '.\target\release\mimetism.exe'
& $app example recipe.json | Out-Host
& $app plan recipe.json plan.json | Out-Host
& $app inspect plan.json | Out-Host
& $app dry-run plan.json --report dry-run.json | Out-Host
```

A completed dry run produces a dispatch report and issues zero desktop input. The same seed, recipe, and generator version produce repeatable timing and event ordering.

## Generate a keyboard plan with an SDK

Plan and check exact text with the Python SDK

```python
from mimetism import Mimetism

client = Mimetism()
plan = client.plan({
    "seed": 42,
    "actions": [
        {"action": "type_text", "text": "Olá, Mimetism!", "mistakes": False},
    ],
})
assert client.dry_run(plan)["status"] == "completed"
client.save_plan(plan, "typing-plan.json")
```

Plan and check exact text with the Node.js SDK

```typescript
import { Mimetism, type Recipe } from "mimetism";

const client = new Mimetism();
const recipe: Recipe = {
  seed: 42,
  actions: [{ action: "type_text", text: "Olá, Mimetism!", mistakes: false }],
};
const plan = await client.plan(recipe);
const report = await client.dryRun(plan);
if (report.status !== "completed") throw new Error(report.error);
await client.savePlan(plan, "typing-plan.json");
```

[Play a saved plan in a test window](playback.md)

## Sources

- src/commands.rs
- src/planner.rs
- tests/sdk_python.py
- tests/sdk_node.mjs

