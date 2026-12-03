# Input capabilities

## Capture, planning, and fitted models

| Input | Capture exercises | Generated plans |
| --- | --- | --- |
| Mouse | Point and click, click and read, double-click, hold, drag and drop, vertical and horizontal wheel. | Seeded recipes and fitted mouse timelines. Both support motion after a click. |
| Keyboard | Copy English or Portuguese sentences and correct prepared text. | Seeded Unicode typing, physical scan-code actions, chords, and optional corrected mistakes. |
| Touch | Tap, double-tap, hold, drag and drop, flick, pan, edge swipe, and two- or three-finger exercises. | Seeded taps, strokes, flicks, and combined two-finger pinch, spread, rotate, and pan. Custom timelines allow additional contacts within backend limits. |
| Mixed | Dropdown selection and focus-and-type exercises. | Sequences combine mouse, keyboard, and touch in caller-specified order. The caller supplies target geometry and waits. |

The mouse fit learns trajectories and timing. Keyboard and touch profiles learn timing from captured rounds. Seeded recipes remain available for planning before training. A general dropdown discovery API remains in the design proposal.

## Sources

- src/model.rs
- src/planner.rs
- src/planner/typing.rs
- src/training.rs
- src/platform/game.rs

