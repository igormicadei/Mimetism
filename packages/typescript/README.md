# Mimetism for Node

Install the tarball in a Windows x64 project with Node.js 22 or later.

```powershell
npm install C:\path\to\mimetism-0.2.0.tgz
```

```typescript
import { Mimetism, type Recipe } from "mimetism";

const client = new Mimetism();
const recipe: Recipe = {
  seed: 42,
  actions: [{ action: "type_text", text: "Olá!", mistakes: false }],
};
const plan = await client.plan(recipe);
const report = await client.dryRun(plan);
```

Use `mistakes: false` to type the exact text with variable timing, even when a scripted `correction` is present. Use `mistakes: true` to allow seeded key slips, omissions and repairs. A supplied `correction` chooses a scripted repair in that mode. Omitting `mistakes` types cleanly by default and honors any scripted correction.

```typescript
const numericPlan = await client.plan({
  seed: 7,
  actions: [{
    action: "type_text",
    text: "734900182674509123",
    mistakes: true,
    keyboard_layout: "abnt2",
    mistake_characters: "numbers",
  }],
});
```

Use `mistake_characters` to allow `"any"`, `"letters"` or `"numbers"`. The number filter uses ASCII digits. `keyboard_layout` accepts `"us"`, `"abnt2"` or `"azerty"` and controls nearby keys and Shift slips. Set `language` to `"en"`, `"pt-BR"` or `"fr"` to enable close-word substitutions from built-in lists. Every generated typo has a timed repair.

The package contains JavaScript, TypeScript declarations and the Windows runtime. Use `launchApp()` for the interactive capture, training and testing workspace. The returned handle has a process ID and a `wait()` method. Use `listCollections()`, `createCollection()`, `collection()` and `exportCollection()` to work with capture data. Set `dataDir` on the client to select a collections folder.

Use `trainMouse()`, `mouseModel()`, `planMouse()`, `validateMouse()` and `savedInferencePlans()` with fitted mouse models. `planMouse()` and `validateMouse()` accept a collection reference or a standalone fitted model such as `{ kind: "file", path: "mouse-model.json" }`.

```typescript
const plan = await client.planMouse({ kind: "collection", collection_id: collectionId }, {
  task: "point",
  seed: 42,
  start: await client.cursorPosition(),
  target: { left: 400, top: 240, right: 460, bottom: 280 },
});
await client.savePlan(plan, "mouse-plan.json");
```

Use the ID of a fitted collection and replace the rectangle with your target in physical screen pixels. The default layout is the current Windows desktop. Pass an explicit saved layout for offline planning.

Use `layout()`, `cursorPosition()` and `exampleRecipe()` for input geometry. `loadPlan()` and `savePlan()` share the JSON file format with Mimetism. `inspect()`, `dryRun()` and `play()` accept a plan or file path. Select a round from a bundle with the one-based `round` option. `play()` requires an exact window title. Pass an `AbortSignal` to cancel and release held inputs. Keyboard and touch use seeded baseline behavior.

Use `bigint` for seeds above `Number.MAX_SAFE_INTEGER`. Use `savePlan()` to write these seeds to JSON files without rounding.
