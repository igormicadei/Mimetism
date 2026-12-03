# Rust integration

## Use the runtime in process

Add the crate from a local checkout as a Cargo path dependency. Its public modules are model, planner, timeline, and scheduler. The Windows collector, fitted training, and desktop dispatch are executable features exposed through the app or SDK bridge.

Add the Rust library and JSON parser

```toml
[dependencies]
mimetism = { path = "../Mimetism" }
serde_json = "1"
```

Generate and dry-run a timeline in process

```rust
use mimetism::{planner, scheduler};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let recipe: planner::Recipe = serde_json::from_str(
        r#"{"seed":42,"actions":[{"action":"type_text","text":"Hello"}]}"#,
    )?;
    let plan = planner::plan(&recipe)?;
    let report = scheduler::dry_run(&plan)?;
    assert_eq!(report.status, scheduler::Status::Completed);
    Ok(())
}
```

Use model::Layout, Display, Digitizer, Point, and Rect for geometry. planner::plan(&Recipe) returns a validated Timeline. PlanFile deserializes a single Timeline or a bundle. Use plans or select for inspection and select_one for execution. Use Timeline::validate before consuming manually constructed events.

## Implement a scheduler backend

scheduler::play accepts a Timeline, a Backend, a Clock, and a cancellation predicate. Implement Clock::now_us and wait_us with a monotonic microsecond time base. Backend::prepare can validate the target before scheduling. Backend::check can find failures during waits and before dispatch. Backend::dispatch must accept an entire event on success and none on error. Backend::release handles cleanup and defaults to dispatch.

The scheduler validates input state, tracks accepted presses and contacts, and reports attempted releases when a run stops. Keep application-specific targeting and result checks in your backend or test fixture. cargo doc --no-deps --open lists the public Rust types and exact signatures for the current checkout.

## Sources

- Cargo.toml
- src/lib.rs
- src/planner.rs
- src/timeline.rs
- src/scheduler.rs
- tests/timeline.rs

