import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { randomUUID } from "node:crypto";
import { Mimetism, MimetismError } from "mimetism";

const require = createRequire(import.meta.url);
assert.equal(require("mimetism").Mimetism, Mimetism);
const root = process.argv[2];
const { collection_id, layout, target } = JSON.parse(readFileSync(join(root, "fixture.json"), "utf8"));
const seed = 2n ** 64n - 1n;
const client = new Mimetism({ dataDir: join(root, "collections") });
assert(existsSync(client.executable));
assert((await client.layout()).displays.length);
assert((await client.exampleRecipe()).actions.length);
assert.deepEqual(Object.keys(await client.cursorPosition()).sort(), ["x", "y"]);
assert.equal((await client.collection(collection_id)).recognized, 6);
assert.equal((await client.listCollections())[0].collection_id, collection_id);
const created = await client.createCollection("Node SDK fixture", { setup: "single", tasks: ["point"], displays: {} });
assert.equal((await client.collection(created.collection_id)).rounds, 0);
await client.exportCollection(collection_id, join(root, "node export.jsonl"));
assert.equal((await client.savedInferencePlans(collection_id, { layout })).plans.length, 1);
assert.equal((await client.trainMouse(collection_id)).audit.fit_samples, 6);

const model = { kind: "collection", collection_id };
assert.equal((await client.profile({ action: "inspect", device: "mouse", model })).samples, 6);
const fitted = await client.planMouse(model, { ...target, seed });
assert.equal(fitted.seed, seed);
assert.equal(fitted.generator.kind, "mouse_model");
const standalone = await client.planMouse(
  { kind: "file", path: join(root, "modelo de ação.json") }, { ...target, seed },
);
assert.deepEqual(fitted.events, standalone.events);
assert.equal((await client.mouseModel(model, { layout })).conditions[0].task, "point");
const evaluation = await client.validateMouse(model, { layout, seed, rounds: 2 });
assert(evaluation.rounds.every((row) => row.recognized));
assert.equal(evaluation.bundle.plans[0].seed, seed);
assert.equal(evaluation.bundle.plans[1].seed, 0);
assert.equal((await client.dryRun(evaluation.bundle, { round: 2 })).status, "completed");
await assert.rejects(client.dryRun(evaluation.bundle), MimetismError);

const mixed = await client.loadPlan(join(root, "mixed plano.json"));
assert.equal(mixed.seed, seed);
const path = join(root, "node plan.json");
await client.savePlan(mixed, path);
assert.deepEqual(await client.loadPlan(path), mixed);
assert.equal((await client.inspect(path))[0].seed, seed);
assert.equal((await client.dryRun(path)).dispatches.length, mixed.events.length);
assert.equal((await client.plan({ seed, actions: [{ action: "type_text", text: "Olá 👋" }] })).seed, seed);
await assert.rejects(client.plan({ seed: Number.MAX_SAFE_INTEGER + 1, actions: [] }), TypeError);

for (const [mistakes, backspaces] of [[true, 2], [false, 0]]) {
  const typing = await client.plan({
    seed: 7,
    actions: [{
      action: "type_text", text: "734900182674509123", mistakes,
      keyboard_layout: "abnt2", mistake_characters: "numbers",
    }],
  });
  const pressed = typing.events.filter((event) => event.kind === "key" && event.down).map((event) => event.key);
  assert.equal(pressed.filter((key) => key.mode === "scan" && key.code === 14).length, backspaces);
  assert(pressed.filter((key) => key.mode === "unicode").every(({ unit }) => unit >= 48 && unit <= 57));
  assert.equal((await client.dryRun(typing)).status, "completed");
}

const words = await client.plan({
  seed: 30,
  actions: [{ action: "type_text", text: "schedule", mistakes: true, language: "en", mistake_characters: "letters" }],
});
const typed = words.events.filter((event) => event.kind === "key" && event.down && event.key.mode === "unicode")
  .map((event) => String.fromCharCode(event.key.unit)).join("");
assert.equal(typed, "calendarschedule");

const controller = new AbortController();
const playing = client.play(path, { windowTitle: "SDK smoke " + randomUUID(), signal: controller.signal });
setTimeout(() => controller.abort(), 150);
assert.equal((await playing).status, "cancelled");
console.log("npm tarball passed installed CommonJS and ESM SDK smoke checks");
