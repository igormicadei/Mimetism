# FAQ

## Do I need training data?

Seeded recipes work without a collection. Fitting a mouse model needs successful samples from the exercises and layouts you want to use. Use held-out timing and fresh inference rounds to evaluate the fit.

## Do I need a touchscreen?

Touch capture needs a compatible digitizer. You can plan and dry-run touch gestures from a display layout without collecting touch data. Live dispatch depends on Windows touch injection and the receiving app’s gesture handling.

## Does playback emulate a USB or serial device?

The current Windows backend uses native software input APIs. Use the timestamped JSON timeline if you need to consume the events in a custom backend.

## Sources

- src/planner.rs
- src/training.rs
- src/platform/player.rs

