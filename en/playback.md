# Play a plan on Windows

## Play in a named test window

1. Prepare the test window with controls at the coordinates in the plan. Use the same Windows integrity level as the runtime.
2. Dry-run the plan first. Start play with the exact target window title. Focus it within 12 seconds and leave it in the foreground.
3. Read the report and check the receiving app's own state or logs. Change focus or use Ctrl+C in the attached console to stop. SDK callers can signal cancellation.

Replace the title with your local test window’s exact title

```powershell
$app = '.\target\release\mimetism.exe'
& $app dry-run plan.json | Out-Host
& $app play plan.json --window-title 'My test window' --report playback.json | Out-Host
```

For multi-round bundles add --round N. Coordinate plans require a compatible live layout. Native playback uses Windows keyboard and mouse injection and touch injection. Keep the target focused until the run ends. Mimetism attempts cleanup releases for held input after interruption or failure.

## Interpret a dispatch report

status is completed, cancelled, or failed. Each dispatch records seq, planned_us, attempted_us, finished_us and accepted. cleanup lists attempted releases and any errors. Accepted means that the backend accepted the dispatch. Use the receiving application's state to check that a control actually changed.

## Sources

- src/platform/player.rs
- src/scheduler.rs
- src/commands.rs
- src/sdk.rs

