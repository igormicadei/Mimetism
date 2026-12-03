# Capture data

## Create or resume a collection

1. Open Collect data. In Collection choose New collection or an existing collection. Use Full screen or F11 to expand the dashboard.
2. For a new collection, choose Single display, Multiple displays, or Both setups. Use the exercise group buttons to change the selection and click individual rows to fine-tune the exercises and displays.
3. Choose Practice for three uncounted rounds. Choose Start level or Resume collection to save rounds.
4. Read the instruction by the target and act at your usual pace. In pointing practice, rest the cursor on the start marker until the next cue appears.

![Fullscreen pointing practice with a rest marker](../assets/practice.png)

The practice arena places the cue near the target and keeps Pause in the upper-right corner.

## Work through the exercise families

- Mouse. Follow the target cue to click, read, double-click or hold. Drag the tile to its outline or use the indicated wheel to find the requested item. After a click, move or rest your hand as you normally would.
- Typing. Copy or edit the phrase and submit it. Natural corrections are recorded during the round.
- Touch. Use the number of fingers shown for taps, holds, drags, swipes, pinches, rotations, or transforms. The active touchscreen must report enough simultaneous contacts.
- Mixed input. Select the requested option in the dropdown or use the prompted device to focus the input field before you type.

## Check coverage, stop, and continue later

1. Check the progress panel and Coverage for outstanding exercises and regions. A level contains 20 usable rounds when enough challenges remain.
2. Press Esc or choose Pause during a round to return to the dashboard. Choose Save and exit, then reopen the same collection to continue another day.
3. Choose Finish when offered to stop at the initial calibration target, or keep collecting. Use Export for a JSON Lines copy and Data folder to locate the files. Delete permanently removes the selected collection after confirmation.

The coverage target depends on exercises and layout. Point and click targets 150 usable trials on a single display, 60 for each selected display in a multi-display setup, and 30 for each eligible directed crossing. Crossings also need 20 recognized trials. Point and tap exercise zones cover the center, edges and corners. Touch is limited to the digitizer area and supported contact count.

Usable and recognized rounds are tracked separately. A complete miss can contribute to usable coverage but does not satisfy recognized quotas. Practice and interrupted rounds are excluded. Monitor arrangement, bounds, DPI, and rotation influence layout-specific coverage. Switch to the intended Windows display setup when recording the other part of a Both setups collection.

## Collection data and timing

Collections default to %LOCALAPPDATA%\\Mimetism\\Collections. An existing legacy HumanInteraction folder is used if the new folder is absent. Change the root with --data-dir, Python data_dir, or Node.js dataDir. Keep one writer per root and back up the collection directory before deleting it or sharing data.

The manifest stores selected exercises and setup. Session files store clock origin, display geometry and input settings. Trial JSON Lines contain the cue, outcome, and ordered events including device data and text edits during exercises. Capture is limited to the active round in the game’s own windows. Cue time is a paint-submission estimate of visual presentation. Raw motion units and cursor pixels are separate fields.

## Sources

- src/platform/mod.rs
- src/platform/paint.rs
- src/platform/paint/dashboard.rs
- src/platform/game.rs
- src/model.rs
- src/storage.rs

