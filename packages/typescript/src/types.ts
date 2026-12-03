/** An unsigned 64-bit seed. Use bigint outside the safe integer range. */
export type Seed = number | bigint;
export type MouseButton = "left" | "right" | "middle";
export type MouseTask = "point" | "read" | "double" | "hold" | "drag" | "scroll_vertical" | "scroll_horizontal";
export type CollectionTask = MouseTask
  | "copy_english" | "copy_portuguese" | "edit" | "tap" | "double_tap" | "touch_hold"
  | "touch_drag" | "swipe" | "pan" | "pinch" | "spread" | "rotate_left" | "rotate_right"
  | "two_finger_pan" | "transform" | "multi_tap" | "multi_swipe" | "edge_swipe" | "dropdown"
  | "focus_and_type";

export interface Point { x: number; y: number }
export interface Rect { left: number; top: number; right: number; bottom: number }
export interface Digitizer { index: number; sensor_himetric: Rect; screen: Rect; contacts: number }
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
export interface Layout { outputs: number; displays: Display[] }

export type ScanKey = { mode: "scan"; code: number; extended?: boolean };
export type Key = ScanKey | { mode: "unicode"; unit: number };
export type Follow = { mode: "off" | "settle" } | { mode: "park"; target: Rect };
export interface Correction { after_chars: number; wrong_ascii: string; pause_ms?: number }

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

export interface Recipe { seed: Seed; actions: Action[]; layout?: Layout | null; mouse_start?: Point | null }

export interface Contact {
  id: number;
  phase: "down" | "move" | "up" | "cancel";
  point: Point;
  area?: Rect;
  pressure?: number;
  orientation?: number;
}
export type EventKind =
  | { kind: "mouse_move"; point: Point }
  | { kind: "mouse_button"; button: MouseButton; down: boolean }
  | { kind: "mouse_wheel"; delta: number; horizontal: boolean }
  | { kind: "key"; key: Key; down: boolean }
  | { kind: "touch_frame"; contacts: Contact[] };
export type Event = EventKind & { t_us: number; seq: number };
export interface MouseCondition { task: MouseTask; from: number; to: number }
export type Generator =
  | { kind: "baseline"; version: number }
  | {
      kind: "mouse_model"; version: number; trained_unix_ms: number;
      fitted_layout_key: string; condition: MouseCondition;
    };

export interface Timeline { schema_version: number; generator: Generator; seed: Seed; events: Event[]; layout?: Layout }
export interface PlanBundle { bundle_version: number; plans: Timeline[] }
export type Plan = Timeline | PlanBundle;
export type PlanSource = Plan | string;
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

export interface Dispatch {
  seq: number;
  planned_us: number;
  attempted_us: number;
  finished_us: number;
  accepted: boolean;
}
export interface Cleanup { event: EventKind; accepted: boolean; error?: string }
export interface PlaybackReport {
  status: "completed" | "cancelled" | "failed";
  elapsed_us: number;
  dispatches: Dispatch[];
  cleanup: Cleanup[];
  error?: string;
}

export interface CollectionOptions {
  setup: "single" | "multi" | "both";
  tasks: CollectionTask[];
  displays: Record<string, string[]>;
}
export interface CollectionManifest {
  schema_version: number;
  quota_version: number;
  collection_id: string;
  name: string;
  created_unix_ms: number;
  options: CollectionOptions;
}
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
export interface CollectionInfo {
  manifest: CollectionManifest;
  sessions: CaptureSession[];
  rounds: number;
  usable: number;
  recognized: number;
  mouse_audit: Audit;
  warnings: string[];
}
export type ModelSource = { kind: "collection"; collection_id: string } | { kind: "file"; path: string };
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
export interface ScrollList { row_px: number; max_offset_px: number; item: number }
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
export interface ValidationRound {
  condition: MouseCondition;
  recognized: boolean;
  outcome: string;
  applied_events: number;
  elapsed_us: number;
}
export interface MouseValidation {
  trained_unix_ms: number;
  layout_key: string;
  rounds: ValidationRound[];
  bundle: PlanBundle;
}
