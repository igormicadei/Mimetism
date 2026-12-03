/**
 * PT-BR: Cliente Node.js para planejamento, gestão de capturas, validação de modelos e reprodução no Windows.
 * EN: Node.js client for planning, capture management, model validation, and Windows playback.
 */

import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { join, resolve } from "node:path";
import type {
  CollectionInfo, CollectionManifest, CollectionOptions, Layout, ModelInfo, ModelSource,
  MouseTarget, MouseValidation, Plan, PlanBundle, PlanSource, PlanSummary, PlaybackReport, Point,
  ProfileInfo, ProfileRequest, Recipe, Seed, Timeline,
} from "./types.js";

export type * from "./types.js";

const protocolVersion = 1;
const rawJSON = (JSON as typeof JSON & { rawJSON(raw: string): object }).rawJSON;
const parseWithSource = JSON.parse as (
  text: string, reviver: (key: string, value: unknown, context?: { source?: string }) => unknown,
) => unknown;

/**
 * PT-BR: Converta a solicitação em JSON preservando inteiros grandes e rejeitando números não finitos.
 * EN: Serialize the request to JSON while preserving large integers and rejecting non-finite numbers.
 */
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

/**
 * PT-BR: Decodifique literais inteiros além do limite seguro do JavaScript como bigint.
 * EN: Decode integer literals beyond the safe JavaScript range as bigint.
 */
function decode(text: string): unknown {
  return parseWithSource(text, (_key, value, context) => {
    if (typeof value === "number" && Number.isInteger(value) && !Number.isSafeInteger(value)
      && context?.source && /^-?\d+$/.test(context.source)) {
      return BigInt(context.source);
    }
    return value;
  });
}

/**
 * PT-BR: O runtime Windows falhou ao iniciar, recusou uma solicitação ou retornou uma resposta inválida.
 * EN: The Windows runtime failed to start, rejected a request, or returned an invalid response.
 */
export class MimetismError extends Error {
  /**
   * PT-BR: Crie um erro do SDK e preserve uma causa subjacente opcional.
   * EN: Create an SDK error, preserving an optional underlying cause.
   */
  constructor(message: string, options?: ErrorOptions) {
    super(message, options);
    this.name = "MimetismError";
  }
}

/**
 * PT-BR: Substituições opcionais para o executável nativo e o diretório raiz de coleções.
 * EN: Optional native executable and collections root overrides.
 */
export interface ClientOptions { dataDir?: string; executable?: string }
/**
 * PT-BR: Seleção opcional a partir de um em um pacote de planos.
 * EN: An optional one-based selection from a plan bundle.
 */
export interface RoundOptions { round?: number }
/**
 * PT-BR: Ganchos compatíveis com AbortSignal para cancelamento cooperativo da reprodução.
 * EN: AbortSignal-compatible hooks used for cooperative playback cancellation.
 */
export interface PlaybackSignal {
  readonly aborted: boolean;
  /**
   * PT-BR: Cadastre ou remova o ouvinte de um sinal opcional de cancelamento da reprodução.
   * EN: Register or remove the listener for an optional playback cancellation signal.
   */
  addEventListener(type: "abort", listener: () => void, options?: { once?: boolean }): void;
  /**
   * PT-BR: Cadastre ou remova o ouvinte de um sinal opcional de cancelamento da reprodução.
   * EN: Register or remove the listener for an optional playback cancellation signal.
   */
  removeEventListener(type: "abort", listener: () => void): void;
}
/**
 * PT-BR: Título da janela em primeiro plano, rodada opcional e sinal opcional de cancelamento.
 * EN: Foreground window title, optional bundle round, and optional cancellation signal.
 */
export interface PlayOptions extends RoundOptions { windowTitle: string; signal?: PlaybackSignal }
/**
 * PT-BR: Arranjo, tamanho do lote e semente opcionais para validar o ajuste de mouse.
 * EN: Optional layout, batch size, and seed for fitted mouse validation.
 */
export interface ValidationOptions { layout?: Layout; rounds?: number; seed?: Seed }
/**
 * PT-BR: ID do processo e espera assíncrona para o ambiente aberto.
 * EN: Process ID and asynchronous wait handle for the launched workspace.
 */
export interface AppProcess {
  readonly pid: number | undefined;
  /**
   * PT-BR: Aguarde o fim do ambiente e retorne seu código de saída ou null se encerrado por sinal.
   * EN: Await workspace exit and return its exit code or null if terminated by a signal.
   */
  wait(): Promise<number | null>;
}

/**
 * PT-BR: Envelope interno de uma resposta do protocolo nativo com resultado ou erro.
 * EN: Internal envelope for one native protocol reply with a result or error.
 */
type Response<T> =
  | { protocol_version: number; ok: true; result: T }
  | { protocol_version: number; ok: false; error: string };

/**
 * PT-BR: Use o runtime Windows com caminhos resolvidos a partir do diretório atual do chamador.
 * EN: Invoke the Windows runtime using paths resolved from the caller's working directory.
 */
export class Mimetism {
  readonly executable: string;
  readonly dataDir?: string;

  /**
   * PT-BR: Configure um diretório opcional de coleções e um executável alternativo. O padrão é o runtime Windows incluído no pacote.
   * EN: Configure an optional collection directory and executable override. The Windows runtime bundled with the package is the default.
   */
  constructor(options: ClientOptions = {}) {
    this.executable = options.executable !== undefined
      ? resolve(options.executable)
      : join(__dirname, "..", "bin", "mimetism.exe");
    this.dataDir = options.dataDir === undefined ? undefined : resolve(options.dataDir);
  }

  /**
   * PT-BR: Verifique se o executável existe no Windows antes de preparar a chamada do subprocesso.
   * EN: Check that the executable exists on Windows before preparing the subprocess invocation.
   */
  private command(): string {
    if (process.platform !== "win32") throw new MimetismError("Mimetism needs Windows.");
    if (!existsSync(this.executable)) {
      throw new MimetismError(`Mimetism runtime is missing at ${this.executable}`);
    }
    return this.executable;
  }

  /**
   * PT-BR: Abra o ambiente de captura, treino de mouse e inferência. Retorne um identificador do processo sem aguardar o encerramento.
   * EN: Open the desktop workspace for capture, mouse training, and inference. Return a process handle without waiting for exit.
   */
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
      /**
       * PT-BR: Aguarde o fim do ambiente e retorne seu código de saída ou null se encerrado por sinal.
       * EN: Await workspace exit and return its exit code or null if terminated by a signal.
       */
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

  /**
   * PT-BR: Envie uma solicitação de protocolo a um processo filho e decodifique o resultado. Mantenha a entrada da reprodução aberta para cancelamento.
   * EN: Send one protocol request to a child process and decode its result. Keep playback input open for cancellation.
   */
  private async request<T>(op: string, params: Record<string, unknown> = {}, signal?: PlaybackSignal): Promise<T> {
    const payload = encode({ protocol_version: protocolVersion, op, ...params }) + "\n";
    const child = spawn(this.command(), ["sdk"], { windowsHide: true, stdio: ["pipe", "pipe", "pipe"] });
    const stdout: Buffer[] = [];
    const stderr: Buffer[] = [];
    child.stdout.on("data", (chunk: Buffer) => stdout.push(chunk));
    child.stderr.on("data", (chunk: Buffer) => stderr.push(chunk));
    // The runtime can close its request pipe before the parent observes process exit.
    child.stdin.on("error", () => {});
    /**
     * PT-BR: Feche a entrada do processo filho para solicitar limpeza e encerramento da reprodução.
     * EN: Close the child process input to request playback cleanup and exit.
     */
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

  /**
   * PT-BR: Liste os manifestos no diretório de dados configurado ou padrão do Windows.
   * EN: List collection manifests in the configured or default Windows data root.
   */
  listCollections(): Promise<CollectionManifest[]> {
    return this.request("list_collections", { data_dir: this.dataDir });
  }

  /**
   * PT-BR: Crie uma coleção com o nome, exercícios e arranjo de telas informados. Retorne seu manifesto.
   * EN: Create a named collection with the specified tasks and display setup. Return its manifest.
   */
  createCollection(name: string, options: CollectionOptions): Promise<CollectionManifest> {
    return this.request("create_collection", { data_dir: this.dataDir, name, options });
  }

  /**
   * PT-BR: Leia uma coleção por ID e retorne manifesto, sessões, contagens e auditoria.
   * EN: Read a collection by ID and return its manifest, sessions, counts, and audit.
   */
  collection(collectionId: string): Promise<CollectionInfo> {
    return this.request("collection", { data_dir: this.dataDir, collection_id: collectionId });
  }

  /**
   * PT-BR: Grave a coleção selecionada em um arquivo JSON Lines no caminho informado.
   * EN: Write the selected collection to a JSON Lines file at the given path.
   */
  exportCollection(collectionId: string, path: string): Promise<void> {
    return this.request("export_collection", { data_dir: this.dataDir, collection_id: collectionId, path });
  }

  /**
   * PT-BR: Treine, importe, exporte, consulte ou use um perfil pessoal de entrada.
   * EN: Train, import, export, inspect, or use a personal input profile.
   */
  profile(request: ProfileRequest): Promise<ProfileInfo | Timeline> {
    return this.request("profile", { request, data_dir: this.dataDir });
  }

  /**
   * PT-BR: Ajuste um perfil de mouse a partir da coleção, salve-o e retorne os metadados.
   * EN: Fit a mouse profile from the collection, save it, and return its metadata.
   */
  trainMouse(collectionId: string): Promise<ModelInfo> {
    return this.request("train_mouse", { data_dir: this.dataDir, collection_id: collectionId });
  }

  /**
   * PT-BR: Leia os metadados do perfil. Ao informar um arranjo, retorne também as condições ajustadas disponíveis para ele.
   * EN: Read profile metadata. A supplied layout also returns the available fitted conditions for it.
   */
  mouseModel(model: ModelSource, options: { layout?: Layout } = {}): Promise<ModelInfo> {
    return this.request("mouse_model", { data_dir: this.dataDir, model, layout: options.layout });
  }

  /**
   * PT-BR: Gere uma sequência de mouse ajustada a partir de um modelo e de um alvo em pixels físicos.
   * EN: Generate a fitted mouse timeline from a model and a target in physical desktop pixels.
   */
  planMouse(model: ModelSource, target: MouseTarget): Promise<Timeline> {
    return this.request("plan_mouse", { data_dir: this.dataDir, model, target });
  }

  /**
   * PT-BR: Avalie de 1 a 50 rodadas com semente pelas regras do jogo e retorne resultados e planos.
   * EN: Score a seeded batch of 1 to 50 modeled rounds against the game rules and return outcomes and plans.
   */
  validateMouse(model: ModelSource, options: ValidationOptions = {}): Promise<MouseValidation> {
    return this.request("validate_mouse", { data_dir: this.dataDir, model, ...options });
  }

  /**
   * PT-BR: Leia as sequências de validação salvas. Informe um arranjo compatível para recuperar um relatório antigo.
   * EN: Read a collection's saved validation timelines. Supply a matching layout when recovering a legacy report.
   */
  savedInferencePlans(collectionId: string, options: { layout?: Layout } = {}): Promise<PlanBundle> {
    return this.request("saved_inference_plans", {
      data_dir: this.dataDir, collection_id: collectionId, layout: options.layout,
    });
  }

  /**
   * PT-BR: Leia a geometria, a escala e os recursos de toque das telas atuais do Windows.
   * EN: Read the current Windows display geometry, scaling, and touch capabilities.
   */
  layout(): Promise<Layout> { return this.request("layout"); }
  /**
   * PT-BR: Leia a posição do cursor em pixels físicos com sinal.
   * EN: Read the cursor in signed physical desktop pixels.
   */
  cursorPosition(): Promise<Point> { return this.request("cursor_position"); }
  /**
   * PT-BR: Crie uma receita de referência editável para a tela principal atual.
   * EN: Create an editable baseline recipe for the current primary display.
   */
  exampleRecipe(): Promise<Recipe> { return this.request("example_recipe"); }
  /**
   * PT-BR: Gere uma sequência validada a partir de uma receita ordenada com semente.
   * EN: Generate a validated timeline from an ordered, seeded recipe.
   */
  plan(recipe: Recipe): Promise<Timeline> { return this.request("plan", { recipe }); }
  /**
   * PT-BR: Leia e valide uma sequência ou um pacote de um arquivo JSON.
   * EN: Read and validate a single timeline or bundle from a JSON file.
   */
  loadPlan(path: string): Promise<Plan> { return this.request("load_plan", { path }); }
  /**
   * PT-BR: Valide e grave uma sequência de eventos ou um pacote em arquivo JSON.
   * EN: Validate and write an event timeline or bundle to a JSON file.
   */
  savePlan(plan: Plan, path: string): Promise<void> { return this.request("save_plan", { plan, path }); }

  /**
   * PT-BR: Resuma todos os planos da entrada ou selecione um pelo número de rodada a partir de um.
   * EN: Summarize every plan in the input or select one by its one-based round number.
   */
  inspect(plan: PlanSource, options: RoundOptions = {}): Promise<PlanSummary[]> {
    return this.request("inspect", { plan, round: options.round });
  }

  /**
   * PT-BR: Execute uma sequência com relógio virtual e retorne o relatório sem enviar entradas ao desktop.
   * EN: Run a timeline against a virtual clock and return its dispatch report without sending desktop input.
   */
  dryRun(plan: PlanSource, options: RoundOptions = {}): Promise<PlaybackReport> {
    return this.request("dry_run", { plan, round: options.round });
  }

  /**
   * PT-BR: Envie uma sequência à janela Windows identificada em primeiro plano. Sinalize cancelamento para parar e tentar soltar entradas ativas.
   * EN: Send a timeline to the named foreground Windows window. Signal cancellation to stop and attempt releases.
   */
  play(plan: PlanSource, options: PlayOptions): Promise<PlaybackReport> {
    return this.request("play", { plan, window_title: options.windowTitle, round: options.round }, options.signal);
  }
}
