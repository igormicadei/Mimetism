# Mimetism for Python

Install the Windows x64 wheel with Python 3.11 or later.

```powershell
python -m pip install C:\path\to\mimetism-0.3.0-py3-none-win_amd64.whl
```

```python
from mimetism import Mimetism

client = Mimetism()
plan = client.plan(
    {
        "seed": 42,
        "actions": [{"action": "type_text", "text": "Olá!", "mistakes": False}],
    }
)
report = client.dry_run(plan)
assert report["status"] == "completed"
```

Use `"mistakes": False` to type the exact text with variable timing, even when a scripted `correction` is present. Use `"mistakes": True` to allow seeded key slips, omissions and repairs. A supplied `correction` chooses a scripted repair in that mode. Omitting `mistakes` types cleanly by default and honors any scripted correction.

```python
plan = client.plan(
    {
        "seed": 7,
        "actions": [
            {
                "action": "type_text",
                "text": "734900182674509123",
                "mistakes": True,
                "keyboard_layout": "abnt2",
                "mistake_characters": "numbers",
            }
        ],
    }
)
```

Use `mistake_characters` to allow `"any"`, `"letters"` or `"numbers"`. The number filter uses ASCII digits. `keyboard_layout` accepts `"us"`, `"abnt2"` or `"azerty"` and controls nearby keys and Shift slips. Set `language` to `"en"`, `"pt-BR"` or `"fr"` to enable close-word substitutions from built-in lists. Every generated typo has a timed repair.

The wheel includes the Windows runtime. Use `launch_app()` for the interactive capture, training and testing workspace. Use `list_collections()`, `create_collection()`, `collection()` and `export_collection()` to work with capture data. Set `data_dir` on the client to select a collections folder.

Use `train_mouse()`, `mouse_model()`, `plan_mouse()`, `validate_mouse()` and `saved_inference_plans()` with fitted mouse models. `plan_mouse()` and `validate_mouse()` accept a collection reference or a standalone fitted model such as `{"kind": "file", "path": "mouse-model.json"}`.

```python
model = {"kind": "collection", "collection_id": collection_id}
plan = client.plan_mouse(
    model,
    {
        "task": "point",
        "seed": 42,
        "start": client.cursor_position(),
        "target": {"left": 400, "top": 240, "right": 460, "bottom": 280},
    },
)
client.save_plan(plan, "mouse-plan.json")
```

Use the ID of a fitted collection and replace the rectangle with your target in physical screen pixels. The default layout is the current Windows desktop. Pass an explicit saved layout for offline planning.

Use `layout()`, `cursor_position()` and `example_recipe()` for input geometry. `load_plan()` and `save_plan()` share the JSON file format with Mimetism. `inspect()`, `dry_run()` and `play()` accept a plan or file path. Select a round from a bundle with the one-based `round` argument. `play()` requires an exact window title. Set its optional `threading.Event` to cancel and release held inputs. Keyboard and touch use seeded baseline behavior.

Input and output types are available in `mimetism.types`.
