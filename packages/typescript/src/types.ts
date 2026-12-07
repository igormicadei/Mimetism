/**
 * PT-BR: Contratos públicos de receitas, arranjos, eventos, coleções e modelos compartilhados com o runtime.
 * EN: Public recipe, layout, event, collection, and model contracts shared with the runtime.
 */

/**
 * PT-BR: Uma semente sem sinal de 64 bits. Use bigint acima de Number.MAX_SAFE_INTEGER.
 * EN: An unsigned 64-bit seed. Use bigint beyond Number.MAX_SAFE_INTEGER.
 */
export type Seed = number | bigint;
/**
 * PT-BR: Botões esquerdo, direito e do meio aceitos para mouse.
 * EN: Supported left, right, and middle mouse buttons.
 */
export type MouseButton = "left" | "right" | "middle";
/**
 * PT-BR: Identificadores de exercícios de mouse aceitos por perfis ajustados.
 * EN: Mouse exercise identifiers supported by fitted profiles.
 */
export type MouseTask = "point" | "read" | "double" | "hold" | "drag" | "scroll_vertical" | "scroll_horizontal";
/**
 * PT-BR: Exercícios selecionáveis de mouse, digitação, toque e entradas mistas.
 * EN: Selectable mouse, typing, touch, and mixed-input exercises.
 */
export type CollectionTask = MouseTask
  | "copy_english" | "copy_portuguese" | "copy_french" | "edit" | "tap" | "double_tap" | "touch_hold"
  | "touch_drag" | "swipe" | "pan" | "pinch" | "spread" | "rotate_left" | "rotate_right"
  | "two_finger_pan" | "transform" | "multi_tap" | "multi_swipe" | "edge_swipe" | "dropdown"
  | "focus_and_type";

/**
 * PT-BR: Uma posição no desktop em pixels físicos com sinal.
 * EN: A signed physical desktop position in pixels.
 */
export interface Point { x: number; y: number }
/**
 * PT-BR: Limites em pixels físicos com bordas direita e inferior exclusivas.
 * EN: Physical pixel bounds with exclusive right and bottom edges.
 */
export interface Rect { left: number; top: number; right: number; bottom: number }
/**
 * PT-BR: Mapeamento do digitalizador em HIMETRIC e coordenadas do desktop com sua capacidade de contatos simultâneos.
 * EN: Digitizer mapping in HIMETRIC and desktop coordinates with its simultaneous contact capacity.
 */
export interface Digitizer { index: number; sensor_himetric: Rect; screen: Rect; contacts: number }
/**
 * PT-BR: Geometria, DPI, rotação, frequência e digitalizadores de uma tela do Windows.
 * EN: Windows output geometry, DPI, rotation, refresh rate, and attached digitizers.
 */
export interface Display {
  device: string;
  name: string;
  bounds: Rect;
  primary: boolean;
  dpi: number;
  rotation_degrees: number;
  refresh_hz: number;
  digitizers: Digitizer[];
}
/**
 * PT-BR: Retrato do arranjo com a contagem de saídas do Windows e a geometria de cada tela.
 * EN: A display snapshot with the Windows output count and per-display geometry.
 */
export interface Layout { outputs: number; displays: Display[] }

/**
 * PT-BR: Um código de varredura físico do Windows com indicador opcional de tecla estendida.
 * EN: A Windows physical scan code with an optional extended-key flag.
 */
export type ScanKey = { mode: "scan"; code: number; extended?: boolean };
/**
 * PT-BR: Um código de varredura físico ou uma unidade de código UTF-16.
 * EN: A physical scan code or one UTF-16 code unit.
 */
export type Key = ScanKey | { mode: "unicode"; unit: number };
/**
 * PT-BR: Movimento opcional após o clique, incluindo um deslocamento curto ou alvo de repouso.
 * EN: Optional post-click motion, including a drift or parking target.
 */
export type Follow = { mode: "off" | "settle" } | { mode: "park"; target: Rect };
/**
 * PT-BR: Uma inserção e correção programadas após um deslocamento em pontos de código Unicode.
 * EN: A scripted insertion and repair after a Unicode code-point offset.
 */
export interface Correction { after_chars: number; wrong_ascii: string; pause_ms?: number }

/**
 * PT-BR: Uma ação de receita identificada com geometria ou tempos específicos do tipo.
 * EN: One tagged recipe action with type-specific geometry or timing parameters.
 */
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
    };

/**
 * PT-BR: Lista de ações com semente e campos opcionais de arranjo de telas e posição inicial do cursor.
 * EN: Seeded action list with optional layout and initial cursor position.
 */
export interface Recipe { seed: Seed; actions: Action[]; layout?: Layout | null; mouse_start?: Point | null }

/**
 * PT-BR: ID e fase de um contato com posição, área opcional, pressão e orientação.
 * EN: One contact ID and phase with position and optional area, pressure, and orientation.
 */
export interface Contact {
  id: number;
  phase: "down" | "move" | "up" | "cancel";
  point: Point;
  area?: Rect;
  pressure?: number;
  orientation?: number;
}
/**
 * PT-BR: Dados do evento de mouse, teclado ou quadro completo de toque.
 * EN: Event payload for mouse, keyboard, or a complete touch frame.
 */
export type EventKind =
  | { kind: "mouse_move"; point: Point }
  | { kind: "mouse_button"; button: MouseButton; down: boolean }
  | { kind: "mouse_wheel"; delta: number; horizontal: boolean }
  | { kind: "key"; key: Key; down: boolean }
  | { kind: "touch_frame"; contacts: Contact[] };
/**
 * PT-BR: Um evento com tempo em microssegundos e índice de sequência a partir de zero.
 * EN: One event with a microsecond timestamp and zero-based sequence index.
 */
export type Event = EventKind & { t_us: number; seq: number };
/**
 * PT-BR: Exercício de mouse ajustado e índices das telas de origem e destino.
 * EN: Fitted mouse exercise and origin and destination display indices.
 */
export interface MouseCondition { task: MouseTask; from: number; to: number }
/**
 * PT-BR: Origem de uma sequência de referência ou de um perfil ajustado.
 * EN: Provenance of a baseline or fitted profile timeline.
 */
export type Generator =
  | { kind: "baseline"; version: number }
  | { kind: "timing_profile"; version: number; device: InputDevice; trained_unix_ms: number }
  | {
      kind: "mouse_model"; version: number; trained_unix_ms: number;
      fitted_layout_key: string; condition: MouseCondition;
    };

/**
 * PT-BR: Sequência versionada de eventos com semente, origem e retrato opcional das telas.
 * EN: Versioned sequence of events with a seed, provenance, and optional display snapshot.
 */
export interface Timeline { schema_version: number; generator: Generator; seed: Seed; events: Event[]; layout?: Layout }
/**
 * PT-BR: Contêiner versionado de uma ou mais sequências independentes.
 * EN: Versioned container for one or more independent timelines.
 */
export interface PlanBundle { bundle_version: number; plans: Timeline[] }
/**
 * PT-BR: Uma sequência validada ou um pacote de sequências.
 * EN: A validated timeline or a bundle of timelines.
 */
export type Plan = Timeline | PlanBundle;
/**
 * PT-BR: Um plano em memória ou o caminho de um arquivo de plano JSON.
 * EN: An inline plan or the path to a JSON plan file.
 */
export type PlanSource = Plan | string;
/**
 * PT-BR: Totais de eventos, duração, semente e origem de uma sequência.
 * EN: Event totals, duration, seed, and provenance for one timeline.
 */
export interface PlanSummary {
  schema_version: number;
  generator: Generator;
  seed: Seed;
  duration_us: number;
  display_count: number | null;
  mouse_events: number;
  keyboard_events: number;
  touch_frames: number;
}

/**
 * PT-BR: Resultado de envio com tempos planejado, tentado e finalizado em microssegundos.
 * EN: Dispatch result with planned, attempted, and finished times in microseconds.
 */
export interface Dispatch {
  seq: number;
  planned_us: number;
  attempted_us: number;
  finished_us: number;
  accepted: boolean;
}
/**
 * PT-BR: Soltura tentada ao encerrar uma execução, com aceitação e erro opcional.
 * EN: Release attempted while stopping a run, with its acceptance and optional error.
 */
export interface Cleanup { event: EventKind; accepted: boolean; error?: string }
/**
 * PT-BR: Estado da execução, tempo decorrido, tempos de envio e resultados de limpeza.
 * EN: Run status, elapsed time, dispatch timings, and cleanup outcomes.
 */
export interface PlaybackReport {
  status: "completed" | "cancelled" | "failed";
  elapsed_us: number;
  dispatches: Dispatch[];
  cleanup: Cleanup[];
  error?: string;
}

/**
 * PT-BR: Arranjo alvo, nomes dos exercícios e seleção opcional de telas por arranjo.
 * EN: Target display setup, exercise names, and optional per-layout display selection.
 */
export interface CollectionOptions {
  setup: "single" | "multi" | "both";
  tasks: CollectionTask[];
  displays: Record<string, string[]>;
}
/**
 * PT-BR: ID da coleção, instante de criação, opções de captura e versões de armazenamento.
 * EN: Collection ID, creation timestamp, capture options, and storage versions.
 */
export interface CollectionManifest {
  schema_version: number;
  quota_version: number;
  collection_id: string;
  name: string;
  created_unix_ms: number;
  options: CollectionOptions;
}
/**
 * PT-BR: Metadados da sessão com a origem do contador de desempenho do Windows e o retrato das telas.
 * EN: Session metadata with the Windows performance counter origin and the display snapshot.
 */
export interface CaptureSession {
  schema_version: number;
  collector_version: string;
  session_id: string;
  collection_id: string;
  started_unix_ms: number;
  qpc_origin: number | bigint;
  qpc_frequency: number;
  layout_key: string;
  layout: Layout;
  settings: Record<string, unknown>;
}
/**
 * PT-BR: Contagens para auditar candidatas ao ajuste, amostras bem-sucedidas, erros, exclusões e movimentos após cliques.
 * EN: Counts used to audit fit candidates, successful samples, misses, exclusions, and post-click tails.
 */
export interface Audit {
  rounds: number;
  recognized: number;
  misses: number;
  excluded: number;
  fit_samples: number;
  sessions: number;
  layouts: number;
  early_movements: number;
  truncated_tails: number;
  by_task: Partial<Record<MouseTask, number>>;
}
/**
 * PT-BR: Manifesto, sessões de captura, totais aproveitáveis e reconhecidos e avisos de recuperação.
 * EN: Collection manifest, capture sessions, usable and recognized totals, and recovery warnings.
 */
export interface CollectionInfo {
  manifest: CollectionManifest;
  sessions: CaptureSession[];
  rounds: number;
  usable: number;
  recognized: number;
  mouse_audit: Audit;
  warnings: string[];
}
/**
 * PT-BR: Um modelo indicado pelo ID da coleção ou pelo caminho de um JSON independente.
 * EN: A model selected by collection ID or by standalone JSON file path.
 */
export type ModelSource = { kind: "collection"; collection_id: string } | { kind: "file"; path: string };
/**
 * PT-BR: Contagem de aproximações avaliadas, erros absolutos médios em milissegundos e trajetórias comparadas.
 * EN: Scored approach counts, mean absolute timing errors in milliseconds, and comparison paths.
 */
export interface Holdout {
  train_trials: number;
  test_trials: number;
  scored_approaches: number;
  session_split: boolean;
  cue_to_action_mae_ms: number | null;
  movement_mae_ms: number | null;
  button_hold_mae_ms: number | null;
  recorded_shape: [number, number][];
  fitted_shape: [number, number][];
}
/**
 * PT-BR: Origem do perfil ajustado, auditoria, métricas de validação e dados do arranjo salvo.
 * EN: Fitted profile provenance, audit, holdout metrics, and saved layout data.
 */
export interface ModelInfo {
  model_version: number;
  algorithm: string;
  collection_id: string;
  trained_unix_ms: number;
  audit: Audit;
  holdout: Holdout | null;
  layouts: Record<string, Layout>;
  conditions: MouseCondition[] | null;
}
/**
 * PT-BR: Índice do item de rolagem, altura da linha e deslocamento máximo em pixels físicos.
 * EN: Scroll item index, row size, and maximum offset in physical pixels.
 */
export interface ScrollList { row_px: number; max_offset_px: number; item: number }
/**
 * PT-BR: Exercício de mouse ajustado, semente, início, alvo e geometria ou tempo do exercício.
 * EN: Fitted mouse task, seed, start, target, and task-specific geometry or timing.
 */
export interface MouseTarget {
  task: MouseTask;
  start: Point;
  target: Rect;
  seed: Seed;
  layout?: Layout;
  button?: MouseButton;
  drag_source?: Rect;
  list?: ScrollList;
  hold_us?: number;
  follow_us?: number;
  double_click_us?: number;
}
/**
 * PT-BR: Resultado das regras do jogo e contagens de eventos de uma rodada simulada.
 * EN: Game scoring result and event counts for one simulated round.
 */
export interface ValidationRound {
  condition: MouseCondition;
  recognized: boolean;
  outcome: string;
  applied_events: number;
  elapsed_us: number;
}
/**
 * PT-BR: Arranjo, instante do modelo, resultados por rodada e pacote de planos gerado.
 * EN: Layout, model timestamp, per-round results, and the generated plan bundle.
 */
export interface MouseValidation {
  trained_unix_ms: number;
  layout_key: string;
  rounds: ValidationRound[];
  bundle: PlanBundle;
}


/**
 * PT-BR: Dispositivo representado pelo perfil pessoal.
 * EN: Device represented by a personal profile.
 */
export type InputDevice = "mouse" | "keyboard" | "touch";

/**
 * PT-BR: Operação de perfil para treinar, importar, exportar, consultar ou planejar.
 * EN: Profile operation for training, import, export, inspection, or planning.
 */
export type ProfileRequest = { device: InputDevice; data_dir?: string } & (
  | { action: "train"; collection_id: string; base?: ModelSource }
  | { action: "import"; collection_id: string; path: string }
  | { action: "export"; model: ModelSource; path: string }
  | { action: "inspect"; model: ModelSource }
  | { action: "plan"; model: ModelSource; recipe: Recipe }
);

/**
 * PT-BR: Metadados e quantidade de rodadas do perfil ajustado.
 * EN: Fitted profile metadata and round count.
 */
export interface ProfileInfo {
  device: InputDevice;
  collection_id: string;
  trained_unix_ms: number;
  samples: number;
}
