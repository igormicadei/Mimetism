"""PT-BR: Contratos públicos de receitas, arranjos, eventos, coleções e modelos compartilhados com o runtime.

EN: Public recipe, layout, event, collection, and model contracts shared with the runtime.
"""

from typing import Literal, NotRequired, TypedDict

InputDevice = Literal["mouse", "keyboard", "touch"]
MouseButton = Literal["left", "right", "middle"]
MouseTask = Literal[
    "point", "read", "double", "hold", "drag", "scroll_vertical", "scroll_horizontal"
]
CollectionTask = (
    MouseTask
    | Literal[
        "copy_english",
        "copy_portuguese",
        "copy_french",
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
    """PT-BR: Uma posição no desktop em pixels físicos com sinal.

    EN: A signed physical desktop position in pixels.
    """
    x: int
    y: int


class Rect(TypedDict):
    """PT-BR: Limites em pixels físicos com bordas direita e inferior exclusivas.

    EN: Physical pixel bounds with exclusive right and bottom edges.
    """
    left: int
    top: int
    right: int
    bottom: int


class Digitizer(TypedDict):
    """PT-BR: Mapeamento do digitalizador em HIMETRIC e coordenadas do desktop com sua capacidade de contatos simultâneos.

    EN: Digitizer mapping in HIMETRIC and desktop coordinates with its simultaneous contact capacity.
    """
    index: int
    sensor_himetric: Rect
    screen: Rect
    contacts: int


class Display(TypedDict):
    """PT-BR: Geometria, DPI, rotação, frequência e digitalizadores de uma tela do Windows.

    EN: Windows output geometry, DPI, rotation, refresh rate, and attached digitizers.
    """
    device: str
    name: str
    bounds: Rect
    primary: bool
    dpi: int
    rotation_degrees: int
    refresh_hz: int
    digitizers: list[Digitizer]


class Layout(TypedDict):
    """PT-BR: Retrato do arranjo com a contagem de saídas do Windows e a geometria de cada tela.

    EN: A display snapshot with the Windows output count and per-display geometry.
    """
    outputs: int
    displays: list[Display]


class ScanKey(TypedDict):
    """PT-BR: Um código de varredura físico do Windows com indicador opcional de tecla estendida.

    EN: A Windows physical scan code with an optional extended-key flag.
    """
    mode: Literal["scan"]
    code: int
    extended: NotRequired[bool]


class UnicodeKey(TypedDict):
    """PT-BR: Uma unidade UTF-16 enviada como evento de tecla Unicode no Windows.

    EN: One UTF-16 unit emitted as a Windows Unicode key event.
    """
    mode: Literal["unicode"]
    unit: int


Key = ScanKey | UnicodeKey


class Correction(TypedDict):
    """PT-BR: Uma inserção e correção programadas após um deslocamento em pontos de código Unicode.

    EN: A scripted insertion and repair after a Unicode code-point offset.
    """
    after_chars: int
    wrong_ascii: str
    pause_ms: NotRequired[int]


class Park(TypedDict):
    """PT-BR: Afaste o cursor do alvo clicado em direção a outro retângulo.

    EN: Move the cursor away from the clicked target toward another rectangle.
    """
    mode: Literal["park"]
    target: Rect


class Settle(TypedDict):
    """PT-BR: Selecione um pequeno deslocamento após o clique ou desative o movimento posterior.

    EN: Select a small post-click drift or disable follow-through.
    """
    mode: Literal["off", "settle"]


class Click(TypedDict):
    """PT-BR: Aproxime-se de um retângulo e clique, dê clique duplo ou segure o botão selecionado.

    EN: Approach a rectangle and click, double-click, or hold the selected mouse button.
    """
    action: Literal["click"]
    target: Rect
    button: NotRequired[MouseButton]
    count: NotRequired[Literal[1, 2]]
    hold_ms: NotRequired[int]
    follow: NotRequired[Park | Settle]


class Wait(TypedDict):
    """PT-BR: Pause os eventos seguintes da receita por uma duração em milissegundos.

    EN: Pause further recipe events for a duration in milliseconds.
    """
    action: Literal["wait"]
    ms: int


class MouseMove(TypedDict):
    """PT-BR: Aproxime-se de um retângulo a partir da posição planejada do cursor.

    EN: Approach a target rectangle from the planned cursor position.
    """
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
    """PT-BR: Agende um pressionamento ou uma soltura do botão de mouse indicado.

    EN: Schedule one press or release of the specified mouse button.
    """
    action: Literal["mouse_button"]
    button: MouseButton
    down: bool


class Scroll(TypedDict):
    """PT-BR: Emita incrementos de roda com sinal, opcionalmente após mover para um alvo.

    EN: Emit signed wheel increments, optionally after moving toward a target.
    """
    action: Literal["scroll"]
    delta: int
    target: NotRequired[Rect | None]
    horizontal: NotRequired[bool]
    pulses: NotRequired[int]


class KeyTap(TypedDict):
    """PT-BR: Pressione e solte um código de varredura ou unidade Unicode com duração opcional.

    EN: Press and release a scan code or Unicode unit with an optional hold duration.
    """
    action: Literal["key_tap"]
    key: Key
    hold_ms: NotRequired[int]


class KeyPress(TypedDict):
    """PT-BR: Agende um evento de pressão ou soltura para a tecla indicada.

    EN: Send one down or up event for the specified key.
    """
    action: Literal["key_press"]
    key: Key
    down: bool


class Chord(TypedDict):
    """PT-BR: Pressione teclas físicas em ordem e solte-as na ordem inversa.

    EN: Press physical scan keys in order and release them in reverse order.
    """
    action: Literal["chord"]
    keys: list[ScanKey]
    hold_ms: NotRequired[int]


class TypeText(TypedDict):
    """PT-BR: Envie texto Unicode temporizado com erros e correções opcionais com semente ou roteiro.

    EN: Send timed Unicode text with optional seeded or scripted mistakes and repairs.
    """
    action: Literal["type_text"]
    text: str
    mistakes: NotRequired[bool]
    keyboard_layout: NotRequired[Literal["us", "abnt2", "azerty"]]
    language: NotRequired[Literal["en", "pt-BR", "fr"]]
    mistake_characters: NotRequired[Literal["any", "letters", "numbers"]]
    correction: NotRequired[Correction]


class TouchTap(TypedDict):
    """PT-BR: Planeje um ou dois toques em um ponto físico da tela.

    EN: Plan one or two touchscreen taps at a physical point.
    """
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
    """PT-BR: Desloque, redimensione ou gire um par de contatos durante o período informado.

    EN: Translate, scale, or rotate a pair of contacts over the specified duration.
    """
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
    """PT-BR: Lista de ações com semente e campos opcionais de arranjo de telas e posição inicial do cursor.

    EN: Seeded action list with optional layout and initial cursor position.
    """
    seed: int
    actions: list[Action]
    layout: NotRequired[Layout | None]
    mouse_start: NotRequired[Point | None]


class Contact(TypedDict):
    """PT-BR: ID e fase de um contato com posição, área opcional, pressão e orientação.

    EN: One contact ID and phase with position and optional area, pressure, and orientation.
    """
    id: int
    phase: Literal["down", "move", "up", "cancel"]
    point: Point
    area: NotRequired[Rect]
    pressure: NotRequired[int]
    orientation: NotRequired[int]


class EventKind(TypedDict):
    """PT-BR: Dados do evento de mouse, teclado ou quadro completo de toque.

    EN: Event payload for mouse, keyboard, or a complete touch frame.
    """
    kind: Literal["mouse_move", "mouse_button", "mouse_wheel", "key", "touch_frame"]
    point: NotRequired[Point]
    button: NotRequired[MouseButton]
    down: NotRequired[bool]
    delta: NotRequired[int]
    horizontal: NotRequired[bool]
    key: NotRequired[Key]
    contacts: NotRequired[list[Contact]]


class Event(EventKind):
    """PT-BR: Um evento com tempo em microssegundos e índice de sequência a partir de zero.

    EN: One event with a microsecond timestamp and zero-based sequence index.
    """
    t_us: int
    seq: int


MouseCondition = TypedDict(
    "MouseCondition", {"task": MouseTask, "from": int, "to": int}
)


class Generator(TypedDict):
    """PT-BR: Origem de uma sequência de referência ou de um perfil ajustado.

    EN: Provenance of a baseline or fitted profile timeline.
    """
    kind: Literal["baseline", "mouse_model", "timing_profile"]
    device: NotRequired[InputDevice]
    version: int
    trained_unix_ms: NotRequired[int]
    fitted_layout_key: NotRequired[str]
    condition: NotRequired[MouseCondition]


class Timeline(TypedDict):
    """PT-BR: Sequência versionada de eventos com semente, origem e retrato opcional das telas.

    EN: Versioned sequence of events with a seed, provenance, and optional display snapshot.
    """
    schema_version: int
    generator: Generator
    seed: int
    events: list[Event]
    layout: NotRequired[Layout]


class PlanBundle(TypedDict):
    """PT-BR: Contêiner versionado de uma ou mais sequências independentes.

    EN: Versioned container for one or more independent timelines.
    """
    bundle_version: int
    plans: list[Timeline]


Plan = Timeline | PlanBundle


class PlanSummary(TypedDict):
    """PT-BR: Totais de eventos, duração, semente e origem de uma sequência.

    EN: Event totals, duration, seed, and provenance for one timeline.
    """
    schema_version: int
    generator: Generator
    seed: int
    duration_us: int
    display_count: int | None
    mouse_events: int
    keyboard_events: int
    touch_frames: int


class Dispatch(TypedDict):
    """PT-BR: Resultado de envio com tempos planejado, tentado e finalizado em microssegundos.

    EN: Dispatch result with planned, attempted, and finished times in microseconds.
    """
    seq: int
    planned_us: int
    attempted_us: int
    finished_us: int
    accepted: bool


class Cleanup(TypedDict):
    """PT-BR: Soltura tentada ao encerrar uma execução, com aceitação e erro opcional.

    EN: Release attempted while stopping a run, with its acceptance and optional error.
    """
    event: EventKind
    accepted: bool
    error: NotRequired[str]


class PlaybackReport(TypedDict):
    """PT-BR: Estado da execução, tempo decorrido, tempos de envio e resultados de limpeza.

    EN: Run status, elapsed time, dispatch timings, and cleanup outcomes.
    """
    status: Literal["completed", "cancelled", "failed"]
    elapsed_us: int
    dispatches: list[Dispatch]
    cleanup: list[Cleanup]
    error: NotRequired[str]


class CollectionOptions(TypedDict):
    """PT-BR: Arranjo alvo, nomes dos exercícios e seleção opcional de telas por arranjo.

    EN: Target display setup, exercise names, and optional per-layout display selection.
    """
    setup: Literal["single", "multi", "both"]
    tasks: list[CollectionTask]
    displays: dict[str, list[str]]


class CollectionManifest(TypedDict):
    """PT-BR: ID da coleção, instante de criação, opções de captura e versões de armazenamento.

    EN: Collection ID, creation timestamp, capture options, and storage versions.
    """
    schema_version: int
    quota_version: int
    collection_id: str
    name: str
    created_unix_ms: int
    options: CollectionOptions


class CaptureSession(TypedDict):
    """PT-BR: Metadados da sessão com a origem do contador de desempenho do Windows e o retrato das telas.

    EN: Session metadata with the Windows performance counter origin and the display snapshot.
    """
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
    """PT-BR: Contagens para auditar candidatas ao ajuste, amostras bem-sucedidas, erros, exclusões e movimentos após cliques.

    EN: Counts used to audit fit candidates, successful samples, misses, exclusions, and post-click tails.
    """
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
    """PT-BR: Manifesto, sessões de captura, totais aproveitáveis e reconhecidos e avisos de recuperação.

    EN: Collection manifest, capture sessions, usable and recognized totals, and recovery warnings.
    """
    manifest: CollectionManifest
    sessions: list[CaptureSession]
    rounds: int
    usable: int
    recognized: int
    mouse_audit: Audit
    warnings: list[str]


class CollectionModel(TypedDict):
    """PT-BR: Selecione um modelo ajustado pelo ID da coleção.

    EN: Select a fitted model using the collection ID.
    """
    kind: Literal["collection"]
    collection_id: str


class ModelFile(TypedDict):
    """PT-BR: Selecione um arquivo JSON independente de modelo ajustado.

    EN: Select a standalone fitted model JSON file.
    """
    kind: Literal["file"]
    path: str


ModelSource = CollectionModel | ModelFile


class Holdout(TypedDict):
    """PT-BR: Contagem de aproximações avaliadas, erros absolutos médios em milissegundos e trajetórias comparadas.

    EN: Scored approach counts, mean absolute timing errors in milliseconds, and comparison paths.
    """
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
    """PT-BR: Origem do perfil ajustado, auditoria, métricas de validação e dados do arranjo salvo.

    EN: Fitted profile provenance, audit, holdout metrics, and saved layout data.
    """
    model_version: int
    algorithm: str
    collection_id: str
    trained_unix_ms: int
    audit: Audit
    holdout: Holdout | None
    layouts: dict[str, Layout]
    conditions: list[MouseCondition] | None


class ScrollList(TypedDict):
    """PT-BR: Índice do item de rolagem, altura da linha e deslocamento máximo em pixels físicos.

    EN: Scroll item index, row size, and maximum offset in physical pixels.
    """
    row_px: int
    max_offset_px: float
    item: int


class MouseTarget(TypedDict):
    """PT-BR: Exercício de mouse ajustado, semente, início, alvo e geometria ou tempo do exercício.

    EN: Fitted mouse task, seed, start, target, and task-specific geometry or timing.
    """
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
    """PT-BR: Resultado das regras do jogo e contagens de eventos de uma rodada simulada.

    EN: Game scoring result and event counts for one simulated round.
    """
    condition: MouseCondition
    recognized: bool
    outcome: str
    applied_events: int
    elapsed_us: int


class MouseValidation(TypedDict):
    """PT-BR: Arranjo, instante do modelo, resultados por rodada e pacote de planos gerado.

    EN: Layout, model timestamp, per-round results, and the generated plan bundle.
    """
    trained_unix_ms: int
    layout_key: str
    rounds: list[ValidationRound]
    bundle: PlanBundle


class _ProfileOptions(TypedDict):
    """PT-BR: Dispositivo do perfil e diretório opcional de coleções.

    EN: Profile device and optional collection directory.
    """
    device: InputDevice
    data_dir: NotRequired[str]


class TrainProfile(_ProfileOptions):
    """PT-BR: Treine com uma coleção e um perfil base opcional.

    EN: Fit a collection from scratch or refine an optional base profile.
    """
    action: Literal["train"]
    collection_id: str
    base: NotRequired[ModelSource]


class ImportProfile(_ProfileOptions):
    """PT-BR: Instale um perfil salvo em uma coleção.

    EN: Install a saved profile into a collection.
    """
    action: Literal["import"]
    collection_id: str
    path: str


class ExportProfile(_ProfileOptions):
    """PT-BR: Grave o perfil escolhido em um arquivo portátil.

    EN: Write the selected profile to a portable file.
    """
    action: Literal["export"]
    model: ModelSource
    path: str


class InspectProfile(_ProfileOptions):
    """PT-BR: Consulte os metadados do perfil escolhido.

    EN: Inspect the selected profile's metadata.
    """
    action: Literal["inspect"]
    model: ModelSource


class PlanProfile(_ProfileOptions):
    """PT-BR: Planeje com um perfil de teclado ou toque.

    EN: Plan with a fitted keyboard or touch profile.
    """
    action: Literal["plan"]
    model: ModelSource
    recipe: Recipe


ProfileRequest = TrainProfile | ImportProfile | ExportProfile | InspectProfile | PlanProfile


class ProfileInfo(TypedDict):
    """PT-BR: Dispositivo, origem, tempo de ajuste e quantidade de rodadas do perfil.

    EN: Profile device, collection, fit timestamp, and fitted round count.
    """
    device: InputDevice
    collection_id: str
    trained_unix_ms: int
    samples: int
