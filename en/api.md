# Python and Node.js API

## Client configuration

Import Mimetism and MimetismError from mimetism. The Python client takes keyword-only data_dir and executable. The Node.js constructor takes an optional object with dataDir and executable. Relative override paths resolve from the caller’s current directory. Calls are synchronous in Python and return promises in Node.js except launchApp. SDK methods invoke the bundled Windows runtime. Native errors surface as MimetismError.

Recipe, Layout, model and report types are in mimetism.types for Python and are exported from mimetism in TypeScript. JSON fields use snake_case in both SDKs. In Node.js, use bigint for a seed above Number.MAX_SAFE_INTEGER and savePlan for lossless serialization.

## Collections and models

| Python | Node.js | Result and requirements |
| --- | --- | --- |
| launch_app() | launchApp() | Opens the app. Returns Popen in Python or an AppProcess with pid and wait() in Node.js. |
| list_collections() | listCollections() | Collection manifests in the selected root. |
| create_collection(name, options) | createCollection(name, options) | New manifest. Options include setup (single, multi or both), tasks, and a display-selection map keyed by layout. Use {} for the default display selection. |
| collection(id) | collection(id) | Manifest, sessions, counts, audit and recovery warnings. |
| export_collection(id, path) | exportCollection(id, path) | Writes the collection to JSON Lines. |
| train_mouse(id) | trainMouse(id) | Fits and saves the profile. Returns model info and audit. |
| mouse_model(model, layout=…) | mouseModel(model, { layout }) | Model metadata and candidate conditions when a layout is supplied. |
| plan_mouse(model, target) | planMouse(model, target) | A fitted mouse timeline. See the target geometry in the training guide. |
| validate_mouse(model, layout=…, rounds=…, seed=…) | validateMouse(model, { layout, rounds, seed }) | Simulated outcomes and a PlanBundle. 1–50 rounds, default 5. Uses the current layout by default. |
| saved_inference_plans(id, layout=…) | savedInferencePlans(id, { layout }) | PlanBundle from a saved inference run. Pass a matching layout for a legacy run without one. |

Collection IDs come from create or list. A ModelSource is either {"kind":"collection","collection_id":"…"} or {"kind":"file","path":"mouse-model.json"}. Creating a collection or training acquires the data-root write lock. Close an app instance using that root before either operation.

## Plans and playback

| Python | Node.js | Result and requirements |
| --- | --- | --- |
| layout() | layout() | Snapshot of Windows desktop displays and digitizers. |
| cursor_position() | cursorPosition() | Current cursor position in physical desktop pixels. |
| example_recipe() | exampleRecipe() | An editable recipe for the current primary display. |
| plan(recipe) | plan(recipe) | Validated baseline Timeline from a seeded Recipe. |
| load_plan(path) | loadPlan(path) | Read and validate a Timeline or PlanBundle. |
| save_plan(plan, path) | savePlan(plan, path) | Validate and write a Timeline or PlanBundle. |
| inspect(plan, round=…) | inspect(plan, { round }) | PlanSummary array for all selected rounds. |
| dry_run(plan, round=…) | dryRun(plan, { round }) | PlaybackReport from a virtual clock. Select a round for a multi-round bundle. |
| play(plan, window_title=…, round=…, cancel=…) | play(plan, { windowTitle, round, signal }) | PlaybackReport for a foreground window. Use threading.Event or AbortSignal for cooperative cancellation. |

The final three methods accept a Plan object or a JSON file path. Round selection is one-based. Dry-run and live playback reports distinguish completed, cancelled, and failed. An invalid request or precondition can raise an SDK error before creating a report.

## Personal profiles

Call profile(request) in either SDK to train, import, export, inspect, or plan with a personal profile. Transfer commands return ProfileInfo with the device, collection ID, fit time, and fitted round count. A plan request returns a Timeline.

[See the profile request fields](profiles.md)

## Modules, classes, methods and functions

### packages/python/src/mimetism/__init__.py:1 — <module>

Signature and location

```python
packages/python/src/mimetism/__init__.py
```

Public imports for the Mimetism Python SDK.

### packages/python/src/mimetism/client.py:1 — <module>

Signature and location

```python
packages/python/src/mimetism/client.py
```

Python client for the Mimetism executable and its request protocol.

### packages/python/src/mimetism/client.py:39 — MimetismError

Signature and location

```python
class MimetismError(RuntimeError)
```

The Windows runtime failed to start, rejected a request, or returned an invalid response.

### packages/python/src/mimetism/client.py:46 — Mimetism

Signature and location

```python
class Mimetism
```

Invoke the Windows runtime using paths resolved from the caller's working directory.

### packages/python/src/mimetism/client.py:52 — Mimetism.__init__

Signature and location

```python
__init__(self, *, data_dir: PathInput | None=None, executable: PathInput | None=None)
```

Configure an optional collection directory and executable override. The Windows runtime bundled with the package is the default.

### packages/python/src/mimetism/client.py:65 — Mimetism._command

Signature and location

```python
_command(self, *args: str) -> list[str]
```

Check that the executable exists on Windows before preparing the subprocess invocation.

### packages/python/src/mimetism/client.py:76 — Mimetism.launch_app

Signature and location

```python
launch_app(self) -> subprocess.Popen[bytes]
```

Open the desktop workspace for capture, mouse training, and inference. Return a process handle without waiting for exit.

### packages/python/src/mimetism/client.py:92 — Mimetism._request

Signature and location

```python
_request(self, op: str, *, cancel: Event | None=None, **params: object) -> Any
```

Send one protocol request to a child process and decode its result. Keep playback input open for cancellation.

### packages/python/src/mimetism/client.py:145 — Mimetism._play_request

Signature and location

```python
_play_request(child: subprocess.Popen, payload: bytes, cancel: Event | None) -> bytes
```

Wait for the playback reply and close the input pipe when cancellation is signaled.

### packages/python/src/mimetism/client.py:173 — Mimetism.list_collections

Signature and location

```python
list_collections(self) -> list[CollectionManifest]
```

List collection manifests in the configured or default Windows data root.

### packages/python/src/mimetism/client.py:180 — Mimetism.create_collection

Signature and location

```python
create_collection(self, name: str, options: CollectionOptions) -> CollectionManifest
```

Create a named collection with the specified tasks and display setup. Return its manifest.

### packages/python/src/mimetism/client.py:191 — Mimetism.collection

Signature and location

```python
collection(self, collection_id: str) -> CollectionInfo
```

Read a collection by ID and return its manifest, sessions, counts, and audit.

### packages/python/src/mimetism/client.py:200 — Mimetism.export_collection

Signature and location

```python
export_collection(self, collection_id: str, path: PathInput) -> None
```

Write the selected collection to a JSON Lines file at the given path.

### packages/python/src/mimetism/client.py:212 — Mimetism.profile

Signature and location

```python
profile(self, request: ProfileRequest) -> ProfileInfo | Timeline
```

Train, import, export, inspect, or use a personal input profile.

### packages/python/src/mimetism/client.py:219 — Mimetism.train_mouse

Signature and location

```python
train_mouse(self, collection_id: str) -> ModelInfo
```

Fit a mouse profile from the collection, save it, and return its metadata.

### packages/python/src/mimetism/client.py:228 — Mimetism.mouse_model

Signature and location

```python
mouse_model(self, model: ModelSource, *, layout: Layout | None=None) -> ModelInfo
```

Read profile metadata. A supplied layout also returns the available fitted conditions for it.

### packages/python/src/mimetism/client.py:239 — Mimetism.plan_mouse

Signature and location

```python
plan_mouse(self, model: ModelSource, target: MouseTarget) -> Timeline
```

Generate a fitted mouse timeline from a model and a target in physical desktop pixels.

### packages/python/src/mimetism/client.py:248 — Mimetism.validate_mouse

Signature and location

```python
validate_mouse(self, model: ModelSource, *, layout: Layout | None=None, rounds: int | None=None, seed: int | None=None) -> MouseValidation
```

Score a seeded batch of 1 to 50 modeled rounds against the game rules and return outcomes and plans.

### packages/python/src/mimetism/client.py:269 — Mimetism.saved_inference_plans

Signature and location

```python
saved_inference_plans(self, collection_id: str, *, layout: Layout | None=None) -> PlanBundle
```

Read a collection's saved validation timelines. Supply a matching layout when recovering a legacy report.

### packages/python/src/mimetism/client.py:283 — Mimetism.layout

Signature and location

```python
layout(self) -> Layout
```

Read the current Windows display geometry, scaling, and touch capabilities.

### packages/python/src/mimetism/client.py:290 — Mimetism.cursor_position

Signature and location

```python
cursor_position(self) -> Point
```

Read the cursor in signed physical desktop pixels.

### packages/python/src/mimetism/client.py:297 — Mimetism.example_recipe

Signature and location

```python
example_recipe(self) -> Recipe
```

Create an editable baseline recipe for the current primary display.

### packages/python/src/mimetism/client.py:304 — Mimetism.plan

Signature and location

```python
plan(self, recipe: Recipe) -> Timeline
```

Generate a validated timeline from an ordered, seeded recipe.

### packages/python/src/mimetism/client.py:311 — Mimetism.load_plan

Signature and location

```python
load_plan(self, path: PathInput) -> Plan
```

Read and validate a single timeline or bundle from a JSON file.

### packages/python/src/mimetism/client.py:318 — Mimetism.save_plan

Signature and location

```python
save_plan(self, plan: Plan, path: PathInput) -> None
```

Validate and write an event timeline or bundle to a JSON file.

### packages/python/src/mimetism/client.py:325 — Mimetism.inspect

Signature and location

```python
inspect(self, plan: Plan | PathInput, *, round: int | None=None) -> list[PlanSummary]
```

Summarize every plan in the input or select one by its one-based round number.

### packages/python/src/mimetism/client.py:334 — Mimetism.dry_run

Signature and location

```python
dry_run(self, plan: Plan | PathInput, *, round: int | None=None) -> PlaybackReport
```

Run a timeline against a virtual clock and return its dispatch report without sending desktop input.

### packages/python/src/mimetism/client.py:343 — Mimetism.play

Signature and location

```python
play(self, plan: Plan | PathInput, *, window_title: str, round: int | None=None, cancel: Event | None=None) -> PlaybackReport
```

Send a timeline to the named foreground Windows window. Signal cancellation to stop and attempt releases.

### packages/python/src/mimetism/client.py:364 — _plan_source

Signature and location

```python
_plan_source(plan: Plan | PathInput) -> Plan | str
```

Pass an inline plan through or resolve a path-like value to a file path string.

### packages/python/src/mimetism/types.py:1 — <module>

Signature and location

```python
packages/python/src/mimetism/types.py
```

Public recipe, layout, event, collection, and model contracts shared with the runtime.

### packages/python/src/mimetism/types.py:40 — Point

Signature and location

```python
class Point(TypedDict)
```

A signed physical desktop position in pixels.

### packages/python/src/mimetism/types.py:49 — Rect

Signature and location

```python
class Rect(TypedDict)
```

Physical pixel bounds with exclusive right and bottom edges.

### packages/python/src/mimetism/types.py:60 — Digitizer

Signature and location

```python
class Digitizer(TypedDict)
```

Digitizer mapping in HIMETRIC and desktop coordinates with its simultaneous contact capacity.

### packages/python/src/mimetism/types.py:71 — Display

Signature and location

```python
class Display(TypedDict)
```

Windows output geometry, DPI, rotation, refresh rate, and attached digitizers.

### packages/python/src/mimetism/types.py:86 — Layout

Signature and location

```python
class Layout(TypedDict)
```

A display snapshot with the Windows output count and per-display geometry.

### packages/python/src/mimetism/types.py:95 — ScanKey

Signature and location

```python
class ScanKey(TypedDict)
```

A Windows physical scan code with an optional extended-key flag.

### packages/python/src/mimetism/types.py:105 — UnicodeKey

Signature and location

```python
class UnicodeKey(TypedDict)
```

One UTF-16 unit emitted as a Windows Unicode key event.

### packages/python/src/mimetism/types.py:117 — Correction

Signature and location

```python
class Correction(TypedDict)
```

A scripted insertion and repair after a Unicode code-point offset.

### packages/python/src/mimetism/types.py:127 — Park

Signature and location

```python
class Park(TypedDict)
```

Move the cursor away from the clicked target toward another rectangle.

### packages/python/src/mimetism/types.py:136 — Settle

Signature and location

```python
class Settle(TypedDict)
```

Select a small post-click drift or disable follow-through.

### packages/python/src/mimetism/types.py:144 — Click

Signature and location

```python
class Click(TypedDict)
```

Approach a rectangle and click, double-click, or hold the selected mouse button.

### packages/python/src/mimetism/types.py:157 — Wait

Signature and location

```python
class Wait(TypedDict)
```

Pause further recipe events for a duration in milliseconds.

### packages/python/src/mimetism/types.py:166 — MouseMove

Signature and location

```python
class MouseMove(TypedDict)
```

Approach a target rectangle from the planned cursor position.

### packages/python/src/mimetism/types.py:186 — MousePress

Signature and location

```python
class MousePress(TypedDict)
```

Schedule one press or release of the specified mouse button.

### packages/python/src/mimetism/types.py:196 — Scroll

Signature and location

```python
class Scroll(TypedDict)
```

Emit signed wheel increments, optionally after moving toward a target.

### packages/python/src/mimetism/types.py:208 — KeyTap

Signature and location

```python
class KeyTap(TypedDict)
```

Press and release a scan code or Unicode unit with an optional hold duration.

### packages/python/src/mimetism/types.py:218 — KeyPress

Signature and location

```python
class KeyPress(TypedDict)
```

Send one down or up event for the specified key.

### packages/python/src/mimetism/types.py:228 — Chord

Signature and location

```python
class Chord(TypedDict)
```

Press physical scan keys in order and release them in reverse order.

### packages/python/src/mimetism/types.py:238 — TypeText

Signature and location

```python
class TypeText(TypedDict)
```

Send timed Unicode text with optional seeded or scripted mistakes and repairs.

### packages/python/src/mimetism/types.py:252 — TouchTap

Signature and location

```python
class TouchTap(TypedDict)
```

Plan one or two touchscreen taps at a physical point.

### packages/python/src/mimetism/types.py:275 — TwoFinger

Signature and location

```python
class TwoFinger(TypedDict)
```

Translate, scale, or rotate a pair of contacts over the specified duration.

### packages/python/src/mimetism/types.py:306 — Recipe

Signature and location

```python
class Recipe(TypedDict)
```

Seeded action list with optional layout and initial cursor position.

### packages/python/src/mimetism/types.py:317 — Contact

Signature and location

```python
class Contact(TypedDict)
```

One contact ID and phase with position and optional area, pressure, and orientation.

### packages/python/src/mimetism/types.py:330 — EventKind

Signature and location

```python
class EventKind(TypedDict)
```

Event payload for mouse, keyboard, or a complete touch frame.

### packages/python/src/mimetism/types.py:345 — Event

Signature and location

```python
class Event(EventKind)
```

One event with a microsecond timestamp and zero-based sequence index.

### packages/python/src/mimetism/types.py:359 — Generator

Signature and location

```python
class Generator(TypedDict)
```

Provenance of a baseline or fitted profile timeline.

### packages/python/src/mimetism/types.py:372 — Timeline

Signature and location

```python
class Timeline(TypedDict)
```

Versioned sequence of events with a seed, provenance, and optional display snapshot.

### packages/python/src/mimetism/types.py:384 — PlanBundle

Signature and location

```python
class PlanBundle(TypedDict)
```

Versioned container for one or more independent timelines.

### packages/python/src/mimetism/types.py:396 — PlanSummary

Signature and location

```python
class PlanSummary(TypedDict)
```

Event totals, duration, seed, and provenance for one timeline.

### packages/python/src/mimetism/types.py:411 — Dispatch

Signature and location

```python
class Dispatch(TypedDict)
```

Dispatch result with planned, attempted, and finished times in microseconds.

### packages/python/src/mimetism/types.py:423 — Cleanup

Signature and location

```python
class Cleanup(TypedDict)
```

Release attempted while stopping a run, with its acceptance and optional error.

### packages/python/src/mimetism/types.py:433 — PlaybackReport

Signature and location

```python
class PlaybackReport(TypedDict)
```

Run status, elapsed time, dispatch timings, and cleanup outcomes.

### packages/python/src/mimetism/types.py:445 — CollectionOptions

Signature and location

```python
class CollectionOptions(TypedDict)
```

Target display setup, exercise names, and optional per-layout display selection.

### packages/python/src/mimetism/types.py:455 — CollectionManifest

Signature and location

```python
class CollectionManifest(TypedDict)
```

Collection ID, creation timestamp, capture options, and storage versions.

### packages/python/src/mimetism/types.py:468 — CaptureSession

Signature and location

```python
class CaptureSession(TypedDict)
```

Session metadata with the Windows performance counter origin and the display snapshot.

### packages/python/src/mimetism/types.py:485 — Audit

Signature and location

```python
class Audit(TypedDict)
```

Counts used to audit fit candidates, successful samples, misses, exclusions, and post-click tails.

### packages/python/src/mimetism/types.py:502 — CollectionInfo

Signature and location

```python
class CollectionInfo(TypedDict)
```

Collection manifest, capture sessions, usable and recognized totals, and recovery warnings.

### packages/python/src/mimetism/types.py:516 — CollectionModel

Signature and location

```python
class CollectionModel(TypedDict)
```

Select a fitted model using the collection ID.

### packages/python/src/mimetism/types.py:525 — ModelFile

Signature and location

```python
class ModelFile(TypedDict)
```

Select a standalone fitted model JSON file.

### packages/python/src/mimetism/types.py:537 — Holdout

Signature and location

```python
class Holdout(TypedDict)
```

Scored approach counts, mean absolute timing errors in milliseconds, and comparison paths.

### packages/python/src/mimetism/types.py:553 — ModelInfo

Signature and location

```python
class ModelInfo(TypedDict)
```

Fitted profile provenance, audit, holdout metrics, and saved layout data.

### packages/python/src/mimetism/types.py:568 — ScrollList

Signature and location

```python
class ScrollList(TypedDict)
```

Scroll item index, row size, and maximum offset in physical pixels.

### packages/python/src/mimetism/types.py:578 — MouseTarget

Signature and location

```python
class MouseTarget(TypedDict)
```

Fitted mouse task, seed, start, target, and task-specific geometry or timing.

### packages/python/src/mimetism/types.py:596 — ValidationRound

Signature and location

```python
class ValidationRound(TypedDict)
```

Game scoring result and event counts for one simulated round.

### packages/python/src/mimetism/types.py:608 — MouseValidation

Signature and location

```python
class MouseValidation(TypedDict)
```

Layout, model timestamp, per-round results, and the generated plan bundle.

### packages/python/src/mimetism/types.py:619 — _ProfileOptions

Signature and location

```python
class _ProfileOptions(TypedDict)
```

Profile device and optional collection directory.

### packages/python/src/mimetism/types.py:628 — TrainProfile

Signature and location

```python
class TrainProfile(_ProfileOptions)
```

Fit a collection from scratch or refine an optional base profile.

### packages/python/src/mimetism/types.py:638 — ImportProfile

Signature and location

```python
class ImportProfile(_ProfileOptions)
```

Install a saved profile into a collection.

### packages/python/src/mimetism/types.py:648 — ExportProfile

Signature and location

```python
class ExportProfile(_ProfileOptions)
```

Write the selected profile to a portable file.

### packages/python/src/mimetism/types.py:658 — InspectProfile

Signature and location

```python
class InspectProfile(_ProfileOptions)
```

Inspect the selected profile's metadata.

### packages/python/src/mimetism/types.py:667 — PlanProfile

Signature and location

```python
class PlanProfile(_ProfileOptions)
```

Plan with a fitted keyboard or touch profile.

### packages/python/src/mimetism/types.py:680 — ProfileInfo

Signature and location

```python
class ProfileInfo(TypedDict)
```

Profile device, collection, fit timestamp, and fitted round count.

### packages/typescript/src/index.ts:1 — <module>

Signature and location

```text
<module>
```

Node.js client for planning, capture management, model validation, and Windows playback.
/

### packages/typescript/src/index.ts:27 — encode

Signature and location

```text
function encode(value: unknown): string
```

Serialize the request to JSON while preserving large integers and rejecting non-finite numbers.
/

### packages/typescript/src/index.ts:44 — decode

Signature and location

```text
function decode(text: string): unknown
```

Decode integer literals beyond the safe JavaScript range as bigint.
/

### packages/typescript/src/index.ts:58 — MimetismError

Signature and location

```text
export class MimetismError extends Error
```

The Windows runtime failed to start, rejected a request, or returned an invalid response.
/

### packages/typescript/src/index.ts:63 — MimetismError.constructor

Signature and location

```text
constructor(message: string, options?: ErrorOptions)
```

Create an SDK error, preserving an optional underlying cause.
/

### packages/typescript/src/index.ts:73 — ClientOptions

Signature and location

```text
export interface ClientOptions
```

Optional native executable and collections root overrides.
/

### packages/typescript/src/index.ts:78 — RoundOptions

Signature and location

```text
export interface RoundOptions
```

An optional one-based selection from a plan bundle.
/

### packages/typescript/src/index.ts:83 — PlaybackSignal

Signature and location

```text
export interface PlaybackSignal
```

AbortSignal-compatible hooks used for cooperative playback cancellation.
/

### packages/typescript/src/index.ts:89 — PlaybackSignal.addEventListener

Signature and location

```text
addEventListener(type: "abort", listener: () => void, options?: { once?: boolean }): void
```

Register or remove the listener for an optional playback cancellation signal.
/

### packages/typescript/src/index.ts:94 — PlaybackSignal.removeEventListener

Signature and location

```text
removeEventListener(type: "abort", listener: () => void): void
```

Register or remove the listener for an optional playback cancellation signal.
/

### packages/typescript/src/index.ts:100 — PlayOptions

Signature and location

```text
export interface PlayOptions extends RoundOptions
```

Foreground window title, optional bundle round, and optional cancellation signal.
/

### packages/typescript/src/index.ts:105 — ValidationOptions

Signature and location

```text
export interface ValidationOptions
```

Optional layout, batch size, and seed for fitted mouse validation.
/

### packages/typescript/src/index.ts:110 — AppProcess

Signature and location

```text
export interface AppProcess
```

Process ID and asynchronous wait handle for the launched workspace.
/

### packages/typescript/src/index.ts:116 — AppProcess.wait

Signature and location

```text
wait(): Promise<number | null>
```

Await workspace exit and return its exit code or null if terminated by a signal.
/

### packages/typescript/src/index.ts:123 — Response

Signature and location

```text
type Response<T> =
  | { protocol_version: number; ok: true; result: T }
  | { protocol_version: number; ok: false; error: string }
```

Internal envelope for one native protocol reply with a result or error.
/

### packages/typescript/src/index.ts:131 — Mimetism

Signature and location

```text
export class Mimetism
```

Invoke the Windows runtime using paths resolved from the caller's working directory.
/

### packages/typescript/src/index.ts:139 — Mimetism.constructor

Signature and location

```text
constructor(options: ClientOptions = {})
```

Configure an optional collection directory and executable override. The Windows runtime bundled with the package is the default.
/

### packages/typescript/src/index.ts:150 — Mimetism.command

Signature and location

```text
private command(): string
```

Check that the executable exists on Windows before preparing the subprocess invocation.
/

### packages/typescript/src/index.ts:162 — Mimetism.launchApp

Signature and location

```text
launchApp(): AppProcess
```

Open the desktop workspace for capture, mouse training, and inference. Return a process handle without waiting for exit.
/

### packages/typescript/src/index.ts:176 — Mimetism.launchApp.wait

Signature and location

```text
async wait()
```

Await workspace exit and return its exit code or null if terminated by a signal.
/

### packages/typescript/src/index.ts:191 — Mimetism.request

Signature and location

```text
private async request<T>(op: string, params: Record<string, unknown> = {}, signal?: PlaybackSignal): Promise<T>
```

Send one protocol request to a child process and decode its result. Keep playback input open for cancellation.
/

### packages/typescript/src/index.ts:204 — Mimetism.request.cancel

Signature and location

```text
const cancel = () => void
```

Close the child process input to request playback cleanup and exit.
/

### packages/typescript/src/index.ts:241 — Mimetism.listCollections

Signature and location

```text
listCollections(): Promise<CollectionManifest[]>
```

List collection manifests in the configured or default Windows data root.
/

### packages/typescript/src/index.ts:249 — Mimetism.createCollection

Signature and location

```text
createCollection(name: string, options: CollectionOptions): Promise<CollectionManifest>
```

Create a named collection with the specified tasks and display setup. Return its manifest.
/

### packages/typescript/src/index.ts:257 — Mimetism.collection

Signature and location

```text
collection(collectionId: string): Promise<CollectionInfo>
```

Read a collection by ID and return its manifest, sessions, counts, and audit.
/

### packages/typescript/src/index.ts:265 — Mimetism.exportCollection

Signature and location

```text
exportCollection(collectionId: string, path: string): Promise<void>
```

Write the selected collection to a JSON Lines file at the given path.
/

### packages/typescript/src/index.ts:273 — Mimetism.profile

Signature and location

```text
profile(request: ProfileRequest): Promise<ProfileInfo | Timeline>
```

Train, import, export, inspect, or use a personal input profile.
/

### packages/typescript/src/index.ts:281 — Mimetism.trainMouse

Signature and location

```text
trainMouse(collectionId: string): Promise<ModelInfo>
```

Fit a mouse profile from the collection, save it, and return its metadata.
/

### packages/typescript/src/index.ts:289 — Mimetism.mouseModel

Signature and location

```text
mouseModel(model: ModelSource, options: { layout?: Layout } = {}): Promise<ModelInfo>
```

Read profile metadata. A supplied layout also returns the available fitted conditions for it.
/

### packages/typescript/src/index.ts:297 — Mimetism.planMouse

Signature and location

```text
planMouse(model: ModelSource, target: MouseTarget): Promise<Timeline>
```

Generate a fitted mouse timeline from a model and a target in physical desktop pixels.
/

### packages/typescript/src/index.ts:305 — Mimetism.validateMouse

Signature and location

```text
validateMouse(model: ModelSource, options: ValidationOptions = {}): Promise<MouseValidation>
```

Score a seeded batch of 1 to 50 modeled rounds against the game rules and return outcomes and plans.
/

### packages/typescript/src/index.ts:313 — Mimetism.savedInferencePlans

Signature and location

```text
savedInferencePlans(collectionId: string, options: { layout?: Layout } = {}): Promise<PlanBundle>
```

Read a collection's saved validation timelines. Supply a matching layout when recovering a legacy report.
/

### packages/typescript/src/index.ts:323 — Mimetism.layout

Signature and location

```text
layout(): Promise<Layout>
```

Read the current Windows display geometry, scaling, and touch capabilities.
/

### packages/typescript/src/index.ts:328 — Mimetism.cursorPosition

Signature and location

```text
cursorPosition(): Promise<Point>
```

Read the cursor in signed physical desktop pixels.
/

### packages/typescript/src/index.ts:333 — Mimetism.exampleRecipe

Signature and location

```text
exampleRecipe(): Promise<Recipe>
```

Create an editable baseline recipe for the current primary display.
/

### packages/typescript/src/index.ts:338 — Mimetism.plan

Signature and location

```text
plan(recipe: Recipe): Promise<Timeline>
```

Generate a validated timeline from an ordered, seeded recipe.
/

### packages/typescript/src/index.ts:343 — Mimetism.loadPlan

Signature and location

```text
loadPlan(path: string): Promise<Plan>
```

Read and validate a single timeline or bundle from a JSON file.
/

### packages/typescript/src/index.ts:348 — Mimetism.savePlan

Signature and location

```text
savePlan(plan: Plan, path: string): Promise<void>
```

Validate and write an event timeline or bundle to a JSON file.
/

### packages/typescript/src/index.ts:354 — Mimetism.inspect

Signature and location

```text
inspect(plan: PlanSource, options: RoundOptions = {}): Promise<PlanSummary[]>
```

Summarize every plan in the input or select one by its one-based round number.
/

### packages/typescript/src/index.ts:362 — Mimetism.dryRun

Signature and location

```text
dryRun(plan: PlanSource, options: RoundOptions = {}): Promise<PlaybackReport>
```

Run a timeline against a virtual clock and return its dispatch report without sending desktop input.
/

### packages/typescript/src/index.ts:370 — Mimetism.play

Signature and location

```text
play(plan: PlanSource, options: PlayOptions): Promise<PlaybackReport>
```

Send a timeline to the named foreground Windows window. Signal cancellation to stop and attempt releases.
/

### packages/typescript/src/types.ts:1 — <module>

Signature and location

```text
<module>
```

Public recipe, layout, event, collection, and model contracts shared with the runtime.
/

### packages/typescript/src/types.ts:10 — Seed

Signature and location

```text
export type Seed = number | bigint
```

An unsigned 64-bit seed. Use bigint beyond Number.MAX_SAFE_INTEGER.
/

### packages/typescript/src/types.ts:15 — MouseButton

Signature and location

```text
export type MouseButton = "left" | "right" | "middle"
```

Supported left, right, and middle mouse buttons.
/

### packages/typescript/src/types.ts:20 — MouseTask

Signature and location

```text
export type MouseTask = "point" | "read" | "double" | "hold" | "drag" | "scroll_vertical" | "scroll_horizontal"
```

Mouse exercise identifiers supported by fitted profiles.
/

### packages/typescript/src/types.ts:25 — CollectionTask

Signature and location

```text
export type CollectionTask = MouseTask
  | "copy_english" | "copy_portuguese" | "edit" | "tap" | "double_tap" | "touch_hold"
  | "touch_drag" | "swipe" | "pan" | "pinch" | "spread" | "rotate_left" | "rotate_right"
  | "two_finger_pan" | "transform" | "multi_tap" | "multi_swipe" | "edge_swipe" | "dropdown"
  | "focus_and_type"
```

Selectable mouse, typing, touch, and mixed-input exercises.
/

### packages/typescript/src/types.ts:35 — Point

Signature and location

```text
export interface Point
```

A signed physical desktop position in pixels.
/

### packages/typescript/src/types.ts:40 — Rect

Signature and location

```text
export interface Rect
```

Physical pixel bounds with exclusive right and bottom edges.
/

### packages/typescript/src/types.ts:45 — Digitizer

Signature and location

```text
export interface Digitizer
```

Digitizer mapping in HIMETRIC and desktop coordinates with its simultaneous contact capacity.
/

### packages/typescript/src/types.ts:50 — Display

Signature and location

```text
export interface Display
```

Windows output geometry, DPI, rotation, refresh rate, and attached digitizers.
/

### packages/typescript/src/types.ts:64 — Layout

Signature and location

```text
export interface Layout
```

A display snapshot with the Windows output count and per-display geometry.
/

### packages/typescript/src/types.ts:70 — ScanKey

Signature and location

```text
export type ScanKey = { mode: "scan"; code: number; extended?: boolean }
```

A Windows physical scan code with an optional extended-key flag.
/

### packages/typescript/src/types.ts:75 — Key

Signature and location

```text
export type Key = ScanKey | { mode: "unicode"; unit: number }
```

A physical scan code or one UTF-16 code unit.
/

### packages/typescript/src/types.ts:80 — Follow

Signature and location

```text
export type Follow = { mode: "off" | "settle" } | { mode: "park"; target: Rect }
```

Optional post-click motion, including a drift or parking target.
/

### packages/typescript/src/types.ts:85 — Correction

Signature and location

```text
export interface Correction
```

A scripted insertion and repair after a Unicode code-point offset.
/

### packages/typescript/src/types.ts:91 — Action

Signature and location

```text
export type Action =
  | { action: "wait"; ms: number }
  | { action: "mouse_move"; target: Rect }
  | { action: "click"; target: Rect; button?: MouseButton; count?: 1 | 2; hold_ms?: number; follow?: Follow }
  | { action: "mouse_drag"; from: Rect; to: Rect; button?: MouseButton }
  | { action: "mouse_button"; button: MouseButton; down: boolean }
  | { action: "scroll"; delta: number; target?: Rect | null; horizontal?: boolean; pulses?: number }
  | { action: "key_tap"; key: Key; hold_ms?: number }
  | { action: "key_press"; key: Key; down: boolean }
  | { action: "chord"; keys: ScanKey[]; hold_ms?: number }
  | {
      action: "type_text"; text: string; mistakes?: boolean; correction?: Correction;
      keyboard_layout?: "us" | "abnt2" | "azerty";
      language?: "en" | "pt-BR" | "fr";
      mistake_characters?: "any" | "letters" | "numbers";
    }
  | { action: "touch_tap"; point: Point; count?: 1 | 2; hold_ms?: number }
  | { action: "touch_stroke"; from: Point; to: Point; duration_ms: number; flick?: boolean }
  | {
      action: "two_finger"; center: Point; span_px: number; duration_ms: number;
      translation?: Point; scale?: number; degrees?: number;
    }
```

One tagged recipe action with type-specific geometry or timing parameters.
/

### packages/typescript/src/types.ts:118 — Recipe

Signature and location

```text
export interface Recipe
```

Seeded action list with optional layout and initial cursor position.
/

### packages/typescript/src/types.ts:124 — Contact

Signature and location

```text
export interface Contact
```

One contact ID and phase with position and optional area, pressure, and orientation.
/

### packages/typescript/src/types.ts:136 — EventKind

Signature and location

```text
export type EventKind =
  | { kind: "mouse_move"; point: Point }
  | { kind: "mouse_button"; button: MouseButton; down: boolean }
  | { kind: "mouse_wheel"; delta: number; horizontal: boolean }
  | { kind: "key"; key: Key; down: boolean }
  | { kind: "touch_frame"; contacts: Contact[] }
```

Event payload for mouse, keyboard, or a complete touch frame.
/

### packages/typescript/src/types.ts:146 — Event

Signature and location

```text
export type Event = EventKind & { t_us: number; seq: number }
```

One event with a microsecond timestamp and zero-based sequence index.
/

### packages/typescript/src/types.ts:151 — MouseCondition

Signature and location

```text
export interface MouseCondition
```

Fitted mouse exercise and origin and destination display indices.
/

### packages/typescript/src/types.ts:156 — Generator

Signature and location

```text
export type Generator =
  | { kind: "baseline"; version: number }
  | { kind: "timing_profile"; version: number; device: InputDevice; trained_unix_ms: number }
  | {
      kind: "mouse_model"; version: number; trained_unix_ms: number;
      fitted_layout_key: string; condition: MouseCondition;
    }
```

Provenance of a baseline or fitted profile timeline.
/

### packages/typescript/src/types.ts:168 — Timeline

Signature and location

```text
export interface Timeline
```

Versioned sequence of events with a seed, provenance, and optional display snapshot.
/

### packages/typescript/src/types.ts:173 — PlanBundle

Signature and location

```text
export interface PlanBundle
```

Versioned container for one or more independent timelines.
/

### packages/typescript/src/types.ts:178 — Plan

Signature and location

```text
export type Plan = Timeline | PlanBundle
```

A validated timeline or a bundle of timelines.
/

### packages/typescript/src/types.ts:183 — PlanSource

Signature and location

```text
export type PlanSource = Plan | string
```

An inline plan or the path to a JSON plan file.
/

### packages/typescript/src/types.ts:188 — PlanSummary

Signature and location

```text
export interface PlanSummary
```

Event totals, duration, seed, and provenance for one timeline.
/

### packages/typescript/src/types.ts:203 — Dispatch

Signature and location

```text
export interface Dispatch
```

Dispatch result with planned, attempted, and finished times in microseconds.
/

### packages/typescript/src/types.ts:214 — Cleanup

Signature and location

```text
export interface Cleanup
```

Release attempted while stopping a run, with its acceptance and optional error.
/

### packages/typescript/src/types.ts:219 — PlaybackReport

Signature and location

```text
export interface PlaybackReport
```

Run status, elapsed time, dispatch timings, and cleanup outcomes.
/

### packages/typescript/src/types.ts:231 — CollectionOptions

Signature and location

```text
export interface CollectionOptions
```

Target display setup, exercise names, and optional per-layout display selection.
/

### packages/typescript/src/types.ts:240 — CollectionManifest

Signature and location

```text
export interface CollectionManifest
```

Collection ID, creation timestamp, capture options, and storage versions.
/

### packages/typescript/src/types.ts:252 — CaptureSession

Signature and location

```text
export interface CaptureSession
```

Session metadata with the Windows performance counter origin and the display snapshot.
/

### packages/typescript/src/types.ts:268 — Audit

Signature and location

```text
export interface Audit
```

Counts used to audit fit candidates, successful samples, misses, exclusions, and post-click tails.
/

### packages/typescript/src/types.ts:284 — CollectionInfo

Signature and location

```text
export interface CollectionInfo
```

Collection manifest, capture sessions, usable and recognized totals, and recovery warnings.
/

### packages/typescript/src/types.ts:297 — ModelSource

Signature and location

```text
export type ModelSource = { kind: "collection"; collection_id: string } | { kind: "file"; path: string }
```

A model selected by collection ID or by standalone JSON file path.
/

### packages/typescript/src/types.ts:302 — Holdout

Signature and location

```text
export interface Holdout
```

Scored approach counts, mean absolute timing errors in milliseconds, and comparison paths.
/

### packages/typescript/src/types.ts:317 — ModelInfo

Signature and location

```text
export interface ModelInfo
```

Fitted profile provenance, audit, holdout metrics, and saved layout data.
/

### packages/typescript/src/types.ts:331 — ScrollList

Signature and location

```text
export interface ScrollList
```

Scroll item index, row size, and maximum offset in physical pixels.
/

### packages/typescript/src/types.ts:336 — MouseTarget

Signature and location

```text
export interface MouseTarget
```

Fitted mouse task, seed, start, target, and task-specific geometry or timing.
/

### packages/typescript/src/types.ts:353 — ValidationRound

Signature and location

```text
export interface ValidationRound
```

Game scoring result and event counts for one simulated round.
/

### packages/typescript/src/types.ts:364 — MouseValidation

Signature and location

```text
export interface MouseValidation
```

Layout, model timestamp, per-round results, and the generated plan bundle.
/

### packages/typescript/src/types.ts:376 — InputDevice

Signature and location

```text
export type InputDevice = "mouse" | "keyboard" | "touch"
```

Device represented by a personal profile.
/

### packages/typescript/src/types.ts:382 — ProfileRequest

Signature and location

```text
export type ProfileRequest = { device: InputDevice; data_dir?: string } & (
  | { action: "train"; collection_id: string; base?: ModelSource }
  | { action: "import"; collection_id: string; path: string }
  | { action: "export"; model: ModelSource; path: string }
  | { action: "inspect"; model: ModelSource }
  | { action: "plan"; model: ModelSource; recipe: Recipe }
)
```

Profile operation for training, import, export, inspection, or planning.
/

### packages/typescript/src/types.ts:394 — ProfileInfo

Signature and location

```text
export interface ProfileInfo
```

Fitted profile metadata and round count.
/

## Sources

- packages/python/src/mimetism/client.py
- packages/python/src/mimetism/types.py
- packages/typescript/src/index.ts
- packages/typescript/src/types.ts
- src/sdk.rs

