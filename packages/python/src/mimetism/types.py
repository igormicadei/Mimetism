from typing import Literal, NotRequired, TypedDict

MouseButton = Literal["left", "right", "middle"]
MouseTask = Literal[
    "point", "read", "double", "hold", "drag", "scroll_vertical", "scroll_horizontal"
]
CollectionTask = (
    MouseTask
    | Literal[
        "copy_english",
        "copy_portuguese",
        "edit",
        "tap",
        "double_tap",
        "touch_hold",
        "touch_drag",
        "swipe",
        "pan",
        "pinch",
        "spread",
        "rotate_left",
        "rotate_right",
        "two_finger_pan",
        "transform",
        "multi_tap",
        "multi_swipe",
        "edge_swipe",
        "dropdown",
        "focus_and_type",
    ]
)


class Point(TypedDict):
    x: int
    y: int


class Rect(TypedDict):
    left: int
    top: int
    right: int
    bottom: int


class Digitizer(TypedDict):
    index: int
    sensor_himetric: Rect
    screen: Rect
    contacts: int


class Display(TypedDict):
    device: str
    name: str
    bounds: Rect
    primary: bool
    dpi: int
    rotation_degrees: int
    refresh_hz: int
    digitizers: list[Digitizer]


class Layout(TypedDict):
    outputs: int
    displays: list[Display]


class ScanKey(TypedDict):
    mode: Literal["scan"]
    code: int
    extended: NotRequired[bool]


class UnicodeKey(TypedDict):
    mode: Literal["unicode"]
    unit: int


Key = ScanKey | UnicodeKey


class Correction(TypedDict):
    after_chars: int
    wrong_ascii: str
    pause_ms: NotRequired[int]


class Park(TypedDict):
    mode: Literal["park"]
    target: Rect


class Settle(TypedDict):
    mode: Literal["off", "settle"]


class Click(TypedDict):
    action: Literal["click"]
    target: Rect
    button: NotRequired[MouseButton]
    count: NotRequired[Literal[1, 2]]
    hold_ms: NotRequired[int]
    follow: NotRequired[Park | Settle]


class Wait(TypedDict):
    action: Literal["wait"]
    ms: int


class MouseMove(TypedDict):
    action: Literal["mouse_move"]
    target: Rect


MouseDrag = TypedDict(
    "MouseDrag",
    {
        "action": Literal["mouse_drag"],
        "from": Rect,
        "to": Rect,
        "button": NotRequired[MouseButton],
    },
)


class MousePress(TypedDict):
    action: Literal["mouse_button"]
    button: MouseButton
    down: bool


class Scroll(TypedDict):
    action: Literal["scroll"]
    delta: int
    target: NotRequired[Rect | None]
    horizontal: NotRequired[bool]
    pulses: NotRequired[int]


class KeyTap(TypedDict):
    action: Literal["key_tap"]
    key: Key
    hold_ms: NotRequired[int]


class KeyPress(TypedDict):
    action: Literal["key_press"]
    key: Key
    down: bool


class Chord(TypedDict):
    action: Literal["chord"]
    keys: list[ScanKey]
    hold_ms: NotRequired[int]


class TypeText(TypedDict):
    action: Literal["type_text"]
    text: str
    mistakes: NotRequired[bool]
    keyboard_layout: NotRequired[Literal["us", "abnt2", "azerty"]]
    language: NotRequired[Literal["en", "pt-BR", "fr"]]
    mistake_characters: NotRequired[Literal["any", "letters", "numbers"]]
    correction: NotRequired[Correction]


class TouchTap(TypedDict):
    action: Literal["touch_tap"]
    point: Point
    count: NotRequired[Literal[1, 2]]
    hold_ms: NotRequired[int]


TouchStroke = TypedDict(
    "TouchStroke",
    {
        "action": Literal["touch_stroke"],
        "from": Point,
        "to": Point,
        "duration_ms": int,
        "flick": NotRequired[bool],
    },
)


class TwoFinger(TypedDict):
    action: Literal["two_finger"]
    center: Point
    span_px: int
    duration_ms: int
    translation: NotRequired[Point]
    scale: NotRequired[float]
    degrees: NotRequired[float]


Action = (
    Wait
    | MouseMove
    | Click
    | MouseDrag
    | MousePress
    | Scroll
    | KeyTap
    | KeyPress
    | Chord
    | TypeText
    | TouchTap
    | TouchStroke
    | TwoFinger
)


class Recipe(TypedDict):
    seed: int
    actions: list[Action]
    layout: NotRequired[Layout | None]
    mouse_start: NotRequired[Point | None]


class Contact(TypedDict):
    id: int
    phase: Literal["down", "move", "up", "cancel"]
    point: Point
    area: NotRequired[Rect]
    pressure: NotRequired[int]
    orientation: NotRequired[int]


class EventKind(TypedDict):
    kind: Literal["mouse_move", "mouse_button", "mouse_wheel", "key", "touch_frame"]
    point: NotRequired[Point]
    button: NotRequired[MouseButton]
    down: NotRequired[bool]
    delta: NotRequired[int]
    horizontal: NotRequired[bool]
    key: NotRequired[Key]
    contacts: NotRequired[list[Contact]]


class Event(EventKind):
    t_us: int
    seq: int


MouseCondition = TypedDict(
    "MouseCondition", {"task": MouseTask, "from": int, "to": int}
)


class Generator(TypedDict):
    kind: Literal["baseline", "mouse_model"]
    version: int
    trained_unix_ms: NotRequired[int]
    fitted_layout_key: NotRequired[str]
    condition: NotRequired[MouseCondition]


class Timeline(TypedDict):
    schema_version: int
    generator: Generator
    seed: int
    events: list[Event]
    layout: NotRequired[Layout]


class PlanBundle(TypedDict):
    bundle_version: int
    plans: list[Timeline]


Plan = Timeline | PlanBundle


class PlanSummary(TypedDict):
    schema_version: int
    generator: Generator
    seed: int
    duration_us: int
    display_count: int | None
    mouse_events: int
    keyboard_events: int
    touch_frames: int


class Dispatch(TypedDict):
    seq: int
    planned_us: int
    attempted_us: int
    finished_us: int
    accepted: bool


class Cleanup(TypedDict):
    event: EventKind
    accepted: bool
    error: NotRequired[str]


class PlaybackReport(TypedDict):
    status: Literal["completed", "cancelled", "failed"]
    elapsed_us: int
    dispatches: list[Dispatch]
    cleanup: list[Cleanup]
    error: NotRequired[str]


class CollectionOptions(TypedDict):
    setup: Literal["single", "multi", "both"]
    tasks: list[CollectionTask]
    displays: dict[str, list[str]]


class CollectionManifest(TypedDict):
    schema_version: int
    quota_version: int
    collection_id: str
    name: str
    created_unix_ms: int
    options: CollectionOptions


class CaptureSession(TypedDict):
    schema_version: int
    collector_version: str
    session_id: str
    collection_id: str
    started_unix_ms: int
    qpc_origin: int
    qpc_frequency: int
    layout_key: str
    layout: Layout
    settings: dict[str, object]


class Audit(TypedDict):
    rounds: int
    recognized: int
    misses: int
    excluded: int
    fit_samples: int
    sessions: int
    layouts: int
    early_movements: int
    truncated_tails: int
    by_task: dict[MouseTask, int]


class CollectionInfo(TypedDict):
    manifest: CollectionManifest
    sessions: list[CaptureSession]
    rounds: int
    usable: int
    recognized: int
    mouse_audit: Audit
    warnings: list[str]


class CollectionModel(TypedDict):
    kind: Literal["collection"]
    collection_id: str


class ModelFile(TypedDict):
    kind: Literal["file"]
    path: str


ModelSource = CollectionModel | ModelFile


class Holdout(TypedDict):
    train_trials: int
    test_trials: int
    scored_approaches: int
    session_split: bool
    cue_to_action_mae_ms: float | None
    movement_mae_ms: float | None
    button_hold_mae_ms: float | None
    recorded_shape: list[list[float]]
    fitted_shape: list[list[float]]


class ModelInfo(TypedDict):
    model_version: int
    algorithm: str
    collection_id: str
    trained_unix_ms: int
    audit: Audit
    holdout: Holdout | None
    layouts: dict[str, Layout]
    conditions: list[MouseCondition] | None


class ScrollList(TypedDict):
    row_px: int
    max_offset_px: float
    item: int


class MouseTarget(TypedDict):
    task: MouseTask
    start: Point
    target: Rect
    seed: int
    layout: NotRequired[Layout]
    button: NotRequired[MouseButton]
    drag_source: NotRequired[Rect]
    list: NotRequired[ScrollList]
    hold_us: NotRequired[int]
    follow_us: NotRequired[int]
    double_click_us: NotRequired[int]


class ValidationRound(TypedDict):
    condition: MouseCondition
    recognized: bool
    outcome: str
    applied_events: int
    elapsed_us: int


class MouseValidation(TypedDict):
    trained_unix_ms: int
    layout_key: str
    rounds: list[ValidationRound]
    bundle: PlanBundle
