import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { join, resolve } from "node:path";
import type {
  CollectionInfo, CollectionManifest, CollectionOptions, Layout, ModelInfo, ModelSource,
  MouseTarget, MouseValidation, Plan, PlanBundle, PlanSource, PlanSummary, PlaybackReport, Point,
  Recipe, Seed, Timeline,
} from "./types.js";

export type * from "./types.js";

const protocolVersion = 1;
const rawJSON = (JSON as typeof JSON & { rawJSON(raw: string): object }).rawJSON;
const parseWithSource = JSON.parse as (
  text: string, reviver: (key: string, value: unknown, context?: { source?: string }) => unknown,
) => unknown;

function encode(value: unknown): string {
  return JSON.stringify(value, (_key, field: unknown) => {
    if (typeof field === "bigint") return rawJSON(field.toString());
    if (typeof field === "number") {
      if (!Number.isFinite(field)) throw new TypeError("Mimetism requires finite numbers.");
      if (Number.isInteger(field) && !Number.isSafeInteger(field)) {
        throw new TypeError("Use bigint for integers outside JavaScript's safe range.");
      }
    }
    return field;
  });
}

function decode(text: string): unknown {
  return parseWithSource(text, (_key, value, context) => {
    if (typeof value === "number" && Number.isInteger(value) && !Number.isSafeInteger(value)
      && context?.source && /^-?\d+$/.test(context.source)) {
      return BigInt(context.source);
    }
    return value;
  });
}

export class MimetismError extends Error {
  constructor(message: string, options?: ErrorOptions) {
    super(message, options);
    this.name = "MimetismError";
  }
}

export interface ClientOptions { dataDir?: string; executable?: string }
export interface RoundOptions { round?: number }
export interface PlaybackSignal {
  readonly aborted: boolean;
  addEventListener(type: "abort", listener: () => void, options?: { once?: boolean }): void;
  removeEventListener(type: "abort", listener: () => void): void;
}
export interface PlayOptions extends RoundOptions { windowTitle: string; signal?: PlaybackSignal }
export interface ValidationOptions { layout?: Layout; rounds?: number; seed?: Seed }
export interface AppProcess {
  readonly pid: number | undefined;
  wait(): Promise<number | null>;
}

type Response<T> =
  | { protocol_version: number; ok: true; result: T }
  | { protocol_version: number; ok: false; error: string };

export class Mimetism {
  readonly executable: string;
  readonly dataDir?: string;

  constructor(options: ClientOptions = {}) {
    this.executable = options.executable !== undefined
      ? resolve(options.executable)
      : join(__dirname, "..", "bin", "mimetism.exe");
    this.dataDir = options.dataDir === undefined ? undefined : resolve(options.dataDir);
  }

  private command(): string {
    if (process.platform !== "win32") throw new MimetismError("Mimetism needs Windows.");
    if (!existsSync(this.executable)) {
      throw new MimetismError(`Mimetism runtime is missing at ${this.executable}`);
    }
    return this.executable;
  }

  /** Open the Windows collection, training and inference workspace. */
  launchApp(): AppProcess {
    const args = this.dataDir === undefined ? [] : ["--data-dir", this.dataDir];
    const child = spawn(this.command(), args, { detached: true, stdio: "ignore" });
    const closed = new Promise<number | null | Error>((done) => {
      child.once("error", done);
      child.once("close", done);
    });
    child.unref();
    return {
      pid: child.pid,
      async wait() {
        child.ref();
        const result = await closed;
        if (result instanceof Error) {
          throw new MimetismError("Could not launch Mimetism.", { cause: result });
        }
        return result;
      },
    };
  }

  private async request<T>(op: string, params: Record<string, unknown> = {}, signal?: PlaybackSignal): Promise<T> {
    const payload = encode({ protocol_version: protocolVersion, op, ...params }) + "\n";
    const child = spawn(this.command(), ["sdk"], { windowsHide: true, stdio: ["pipe", "pipe", "pipe"] });
    const stdout: Buffer[] = [];
    const stderr: Buffer[] = [];
    child.stdout.on("data", (chunk: Buffer) => stdout.push(chunk));
    child.stderr.on("data", (chunk: Buffer) => stderr.push(chunk));
    // The runtime can close its request pipe before the parent observes process exit.
    child.stdin.on("error", () => {});
    const cancel = () => child.stdin.end();
    const closed = new Promise<number | null>((done, fail) => {
      child.once("error", (error) => fail(new MimetismError("Could not start Mimetism.", { cause: error })));
      child.once("close", done);
    });
    if (op === "play") {
      child.stdin.write(payload);
      if (signal?.aborted) cancel();
      else signal?.addEventListener("abort", cancel, { once: true });
    } else {
      child.stdin.end(payload);
    }
    try {
      const code = await closed;
      if (code !== 0) {
        throw new MimetismError(Buffer.concat(stderr).toString("utf8").trim() || `Mimetism exited with code ${code}`);
      }
      let response: Response<T>;
      try {
        response = decode(Buffer.concat(stdout).toString("utf8")) as Response<T>;
      } catch (error) {
        throw new MimetismError("The process did not return an SDK response.", { cause: error });
      }
      if (response?.protocol_version !== protocolVersion) {
        throw new MimetismError("The runtime returned an unsupported SDK protocol version.");
      }
      if (!response.ok) throw new MimetismError(response.error || "Mimetism rejected the request.");
      return response.result;
    } finally {
      signal?.removeEventListener("abort", cancel);
    }
  }

  listCollections(): Promise<CollectionManifest[]> {
    return this.request("list_collections", { data_dir: this.dataDir });
  }

  createCollection(name: string, options: CollectionOptions): Promise<CollectionManifest> {
    return this.request("create_collection", { data_dir: this.dataDir, name, options });
  }

  collection(collectionId: string): Promise<CollectionInfo> {
    return this.request("collection", { data_dir: this.dataDir, collection_id: collectionId });
  }

  exportCollection(collectionId: string, path: string): Promise<void> {
    return this.request("export_collection", { data_dir: this.dataDir, collection_id: collectionId, path });
  }

  trainMouse(collectionId: string): Promise<ModelInfo> {
    return this.request("train_mouse", { data_dir: this.dataDir, collection_id: collectionId });
  }

  mouseModel(model: ModelSource, options: { layout?: Layout } = {}): Promise<ModelInfo> {
    return this.request("mouse_model", { data_dir: this.dataDir, model, layout: options.layout });
  }

  planMouse(model: ModelSource, target: MouseTarget): Promise<Timeline> {
    return this.request("plan_mouse", { data_dir: this.dataDir, model, target });
  }

  validateMouse(model: ModelSource, options: ValidationOptions = {}): Promise<MouseValidation> {
    return this.request("validate_mouse", { data_dir: this.dataDir, model, ...options });
  }

  savedInferencePlans(collectionId: string, options: { layout?: Layout } = {}): Promise<PlanBundle> {
    return this.request("saved_inference_plans", {
      data_dir: this.dataDir, collection_id: collectionId, layout: options.layout,
    });
  }

  layout(): Promise<Layout> { return this.request("layout"); }
  cursorPosition(): Promise<Point> { return this.request("cursor_position"); }
  exampleRecipe(): Promise<Recipe> { return this.request("example_recipe"); }
  plan(recipe: Recipe): Promise<Timeline> { return this.request("plan", { recipe }); }
  loadPlan(path: string): Promise<Plan> { return this.request("load_plan", { path }); }
  savePlan(plan: Plan, path: string): Promise<void> { return this.request("save_plan", { plan, path }); }

  inspect(plan: PlanSource, options: RoundOptions = {}): Promise<PlanSummary[]> {
    return this.request("inspect", { plan, round: options.round });
  }

  dryRun(plan: PlanSource, options: RoundOptions = {}): Promise<PlaybackReport> {
    return this.request("dry_run", { plan, round: options.round });
  }

  /** Dispatch to a visible foreground Windows window. Aborting releases held inputs. */
  play(plan: PlanSource, options: PlayOptions): Promise<PlaybackReport> {
    return this.request("play", { plan, window_title: options.windowTitle, round: options.round }, options.signal);
  }
}
