# Input capabilities

## Capture, planning, and fitted models

| Input | Capture exercises | Generated plans |
| --- | --- | --- |
| Mouse | Point and click, click and read, double-click, hold, drag and drop, vertical and horizontal wheel. | Seeded recipes and fitted mouse timelines. Both support motion after a click. |
| Keyboard | Copy English or Portuguese sentences and correct prepared text. | Seeded Unicode typing, physical scan-code actions, chords, and optional corrected mistakes. |
| Touch | Tap, double-tap, hold, drag and drop, flick, pan, edge swipe, and two- or three-finger exercises. | Seeded taps, strokes, flicks, and combined two-finger pinch, spread, rotate, and pan. Custom timelines allow additional contacts within backend limits. |
| Mixed | Dropdown selection and focus-and-type exercises. | Sequences combine mouse, keyboard, and touch in caller-specified order. The caller supplies target geometry and waits. |

The built-in fit is for mouse input. Keyboard and touch captures are available for analysis and export and use seeded baseline behavior in generated recipes. A general dropdown discovery or selection API is described in the design proposal as future work.

## Sources

- src/model.rs
- src/planner.rs
- src/planner/typing.rs
- src/training.rs
- src/platform/game.rs

