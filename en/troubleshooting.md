# Troubleshooting

## Collection and training issues

| Symptom | What to check |
| --- | --- |
| Data folder is already open | Close the app or concurrent writer using that root and check write access. Use a different data directory to keep independent collections. |
| Touch exercise is unavailable | Select a display with a Windows digitizer and enough simultaneous contacts. |
| Coverage stays incomplete | Open Coverage. Fill missing regions, recognized gestures, and crossings for each enabled setup. Practice and interrupted rounds stay outside the totals. |
| No fitted exercise or timing scores | Check excluded samples and the current layout. Record another session of successful approaches and refit to evaluate holdout timing. |

## Planning and playback issues

| Symptom | What to check |
| --- | --- |
| Runtime missing or unsupported platform | Install the Windows x64 artifact with the bundled runtime. If overriding the executable, verify its path and compatibility. |
| Invalid geometry or held input | Check signed physical coordinates. Pair every press and release and include complete touch frames. Try dry-run again. |
| Window did not become foreground | Copy the exact title and focus the test window within 12 seconds. Verify that the app and Mimetism have the same integrity level. |
| Layout no longer matches | Check monitor positions, resolution, scale, and rotation. Re-export the layout and regenerate the plan. |
| Unsafe integer in Node.js | Use bigint for large seeds and loadPlan or savePlan to preserve them in JSON files. |

## Sources

- src/sdk.rs
- src/storage.rs
- src/platform/mod.rs
- src/platform/player.rs
- src/training.rs
- packages/typescript/src/index.ts

