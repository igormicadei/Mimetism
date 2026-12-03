# Train and share personal profiles

## Get the Windows training app

1. Download the Windows x64 ZIP from GitHub Releases and extract it. Open mimetism.exe to collect data and train on that Windows desktop.
2. To build locally, clone the repository and build with Rust and the Windows MSVC tools. Choose the requested command below to run the app or build the same portable archive.

[Download the latest Windows release](https://github.com/igormicadei/Mimetism/releases/latest)

Compile and open the desktop app

```powershell
cargo build --release --locked
.\target\release\mimetism.exe
```

Build the portable Windows archive and SHA-256 checksum

```powershell
python scripts/build_windows_release.py
```

## Start with a new dataset

1. In Collect data, choose New collection and select the relevant mouse, typing, or touch exercises. Start a level to save the dataset and collect rounds, or resume it later.
2. Open Train model and choose Mouse, Keyboard, or Touch in Profile. Select Train fresh after at least three successful rounds with usable timing for the selected device.
3. Review the fitted round count and timing. Choose Export profile to save the model as portable JSON.

![Keyboard profile dashboard with fitted timing and the Train fresh, Fine-tune, Import profile and Export profile controls](../assets/profiles.png)

The profile selector and training actions share the same page for all devices.

## Import and fine-tune an existing profile

1. Select the destination collection and the device. Choose Import profile and open a matching JSON file. The profile is immediately available in that collection.
2. Record new rounds for the same device in that collection. Return to Train model and choose Fine-tune to add the new successful rounds to the active profile.
3. Export the updated profile to share or move it. Train fresh fits only the selected collection and replaces its active profile for that device.

Current profiles track the identifiers of fitted trials and skip repeats during refinement. Older mouse profiles lack those identifiers. Fine-tune a legacy mouse profile against a separate new collection, or use Train fresh to fit again from its original collection.

## What each profile carries

| Device | File and fitted behavior |
| --- | --- |
| Mouse | mouse-model.json. Reuses the existing trajectory model, including reaction, path, buttons, wheel and movement after a click. Separate display layouts and exercises retain separate fitted conditions. |
| Keyboard | keyboard-profile.json. Learns cue-to-key timing, key hold, gaps between keys, and pauses after spaces. The recipe still controls whether typing mistakes are permitted. |
| Touch | touch-profile.json. Learns reaction time, tap contact duration, double-tap spacing and contact frame intervals from successful exercises. The recipe supplies geometry and any explicit gesture duration. |

Profile files contain derived model parameters and trial identifiers. Use the separate collection export to transfer raw sample streams. The app’s animated Inference tests are for mouse models. Use a profiled keyboard or touch plan and dry_run to inspect its timing.

## Use portable profiles from the engine

The profile operation accepts actions train, import, export, inspect and plan. Select mouse, keyboard or touch with device. For train and import supply a collection_id. For inspect, export and plan supply model as a file path reference or collection ID reference. Export and import also take a path. Leave base out to train fresh, or supply a file or collection model reference to refine it. A data_dir override uses a different collections folder.

Example request to fine-tune a keyboard profile

```json
{
  "action": "train",
  "device": "keyboard",
  "collection_id": "<collection UUID>",
  "base": {
    "kind": "file",
    "path": "keyboard-profile.json"
  }
}
```

Submit a saved profile request and write its result

```powershell
.\mimetism.exe profile request.json result.json | Out-Host
```

Generate a timed keyboard plan from a portable file

```json
{
  "action": "plan",
  "device": "keyboard",
  "model": {
    "kind": "file",
    "path": "keyboard-profile.json"
  },
  "recipe": {
    "seed": 21,
    "actions": [
      {
        "action": "type_text",
        "text": "Hello",
        "mistakes": false
      }
    ]
  }
}
```

The same request can be sent to Mimetism.profile in Python and Node.js or to the profile MCP tool as its request argument. Profile calls return metadata, or a Timeline for plan. For mouse inference, use the existing plan_mouse operation with an imported collection or an exported mouse-model.json.

[Python and Node.js method reference](api.md)

[MCP client setup](mcp.md)

## Sources

- README.md
- src/profile_store.rs
- src/profiles.rs
- src/training.rs
- src/planner.rs
- src/platform/trainer.rs
- src/platform/paint/dashboard.rs
- src/commands.rs
- src/sdk.rs
- src/mcp.rs
- scripts/build_windows_release.py
- tests/test_profiles.py
- tests/test_profile_app.py

