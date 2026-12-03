# Layouts and compatibility

## Physical pixels and display scale

A display is described by signed desktop bounds, DPI, rotation, primary flag, and optional digitizers. Negative coordinates can be valid when a monitor sits left of or above the primary display. DPI is the effective scaling value, with 96 corresponding to 100%. Use the layout command or SDK rather than deriving physical positions from logical UI coordinates.

A capture layout records positions, resolution, scale, and supported contacts. Coverage and fitting distinguish single and multiple displays. Cross-display mouse tasks need a route through adjoining desktop bounds. Coordinated touch stays on one display per gesture. A profile can match a compatible saved layout only when it has suitable fitted conditions. Use the recorded or matching live layout when generating or replaying coordinates.

## Plan validation and limits

- A timeline supports up to 100,000 events and at most 30 minutes. Events are sorted by t_us and use zero-based seq.
- A press must pair with a release. Use accepted phases for each touch contact, supply one complete frame per update, and end with no held inputs.
- A chord requires physical scan codes. Unicode keys carry UTF-16 units. The text planner produces the needed units and pairs.
- Saved display geometry, target window focus, and Windows input permissions all matter for live playback. A dry run checks event structure and scheduling independently of the desktop.

## Sources

- src/model.rs
- src/training.rs
- src/timeline.rs
- src/platform/win.rs
- src/platform/player.rs

