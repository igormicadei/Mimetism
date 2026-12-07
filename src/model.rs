use rand::{RngExt, SeedableRng, rngs::SmallRng};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SCHEMA_VERSION: u32 = 1;
pub const QUOTA_VERSION: u32 = 1;
pub const LEVEL_SIZE: usize = 20;

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseButton {
    #[default]
    Left,
    Right,
    Middle,
}

impl MouseButton {
    pub fn from_label(label: &str) -> Self {
        match label {
            "right" => Self::Right,
            "middle" => Self::Middle,
            _ => Self::Left,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Middle => "middle",
        }
    }

    pub fn for_trial(trial: &Trial) -> Self {
        match (trial.condition.task, trial.variant) {
            (Task::Point | Task::Hold, 1) => Self::Right,
            (Task::Point | Task::Hold, 2) => Self::Middle,
            _ => Self::Left,
        }
    }
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub fn distance(self, other: Self) -> f64 {
        f64::hypot(f64::from(self.x - other.x), f64::from(self.y - other.y))
    }
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(self) -> i32 {
        self.right - self.left
    }
    pub fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub fn centered(point: Point, width: i32, height: i32) -> Self {
        let left = point.x - width / 2;
        let top = point.y - height / 2;
        Self {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    pub fn contains(self, point: Point) -> bool {
        (self.left..self.right).contains(&point.x) && (self.top..self.bottom).contains(&point.y)
    }

    pub fn intersect(self, other: Self) -> Option<Self> {
        let result = Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (result.width() > 0 && result.height() > 0).then_some(result)
    }

    pub fn center(self) -> Point {
        Point {
            x: self.left + self.width() / 2,
            y: self.top + self.height() / 2,
        }
    }

    pub fn zone(self, point: Point) -> usize {
        let x = ((point.x - self.left) * 3 / self.width()).clamp(0, 2);
        let y = ((point.y - self.top) * 3 / self.height()).clamp(0, 2);
        (x + y * 3) as usize
    }

    pub fn clip_point(self, point: Point) -> Point {
        Point {
            x: point.x.clamp(self.left, self.right - 1),
            y: point.y.clamp(self.top, self.bottom - 1),
        }
    }

    fn sample(self, zone: usize, margin: i32, rng: &mut SmallRng) -> Point {
        let x = (zone % 3) as i32;
        let y = (zone / 3) as i32;
        let left = (self.left + self.width() * x / 3).max(self.left + margin);
        let top = (self.top + self.height() * y / 3).max(self.top + margin);
        let right = (self.left + self.width() * (x + 1) / 3).min(self.right - margin);
        let bottom = (self.top + self.height() * (y + 1) / 3).min(self.bottom - margin);
        self.clip_point(Point {
            x: rng.random_range(left..right.max(left + 1)),
            y: rng.random_range(top..bottom.max(top + 1)),
        })
    }
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Digitizer {
    pub index: usize,
    pub sensor_himetric: Rect,
    pub screen: Rect,
    pub contacts: u16,
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Display {
    pub device: String,
    pub name: String,
    pub bounds: Rect,
    pub primary: bool,
    pub dpi: u32,
    pub rotation_degrees: u16,
    pub refresh_hz: u32,
    pub digitizers: Vec<Digitizer>,
}

impl Display {
    pub fn exercise_panel(&self) -> Rect {
        Rect::centered(
            self.bounds.center(),
            self.px(460).min(self.bounds.width() - 24),
            self.px(310).min(self.bounds.height() - 24),
        )
    }
    pub fn touch_area(&self, fingers: u16) -> Option<Rect> {
        self.digitizers
            .iter()
            .filter(|digitizer| digitizer.contacts >= fingers)
            .find_map(|digitizer| self.bounds.intersect(digitizer.screen))
    }

    pub fn px(&self, dip: i32) -> i32 {
        (dip * self.dpi as i32 + 48) / 96
    }
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layout {
    pub outputs: usize,
    pub displays: Vec<Display>,
}

impl Layout {
    pub fn same_capture_layout(&self, other: &Self) -> bool {
        self.outputs == other.outputs
            && self.displays.len() == other.displays.len()
            && self.displays.iter().zip(&other.displays).all(|(a, b)| {
                a.device == b.device
                    && a.bounds == b.bounds
                    && a.primary == b.primary
                    && a.dpi == b.dpi
                    && a.rotation_degrees == b.rotation_degrees
                    && a.refresh_hz == b.refresh_hz
                    && a.digitizers == b.digitizers
            })
    }
    pub fn mode(&self) -> Setup {
        if self.displays.len() == 1 {
            Setup::Single
        } else {
            Setup::Multi
        }
    }

    pub fn key(&self) -> String {
        // Persist the observed geometry as the compatibility key.
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for byte in serde_json::to_vec(self).expect("layout serializes") {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
        format!("{hash:016x}")
    }

    pub fn display_at(&self, point: Point) -> Option<usize> {
        self.displays
            .iter()
            .position(|display| display.bounds.contains(point))
    }

    pub fn seam(&self, a: usize, b: usize) -> Option<(bool, i32, i32, i32)> {
        let from = self.displays[a].bounds;
        let to = self.displays[b].bounds;
        if from.left == to.right || from.right == to.left {
            let start = from.top.max(to.top);
            let end = from.bottom.min(to.bottom);
            let x = if from.left == to.right {
                from.left
            } else {
                from.right
            };
            return (end > start).then_some((true, x, start, end));
        }
        if from.top == to.bottom || from.bottom == to.top {
            let start = from.left.max(to.left);
            let end = from.right.min(to.right);
            let y = if from.top == to.bottom {
                from.top
            } else {
                from.bottom
            };
            return (end > start).then_some((false, y, start, end));
        }
        None
    }

    pub fn reachable(&self, from: usize, to: usize) -> bool {
        let mut seen = BTreeSet::from([from]);
        let mut frontier = vec![from];
        while let Some(current) = frontier.pop() {
            if current == to {
                return true;
            }
            for neighbor in 0..self.displays.len() {
                if self.seam(current, neighbor).is_some() && seen.insert(neighbor) {
                    frontier.push(neighbor);
                }
            }
        }
        false
    }
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TypingLanguage {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "pt-BR")]
    BrazilianPortuguese,
    #[serde(rename = "fr")]
    French,
}

impl TypingLanguage {
    pub const ALL: [Self; 3] = [Self::English, Self::BrazilianPortuguese, Self::French];

    pub fn copy_task(self) -> Task {
        match self {
            Self::English => Task::CopyEnglish,
            Self::BrazilianPortuguese => Task::CopyPortuguese,
            Self::French => Task::CopyFrench,
        }
    }

    pub fn sentences(self) -> &'static [&'static str] {
        match self {
            Self::English => ENGLISH,
            Self::BrazilianPortuguese => PORTUGUESE,
            Self::French => FRENCH,
        }
    }

    fn corrections(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::English => &[
                (
                    "The receipt is inside the envelope.",
                    "The reciept is inside the envelope.",
                ),
                (
                    "Please bring a jacket and an umbrella.",
                    "Please bring a jaket and an umbrella.",
                ),
                (
                    "I left your keys beside the book.",
                    "I left your keys besides the book.",
                ),
                (
                    "We took the train home after dinner.",
                    "We took the train home aftre dinner.",
                ),
            ],
            Self::BrazilianPortuguese => &[
                (
                    "O ônibus passa às oito horas.",
                    "O onibus passa às oito horas.",
                ),
                (
                    "Comprei pão e queijo para o café.",
                    "Comprei pão e quejo para o café.",
                ),
                (
                    "A próxima reunião será na quarta-feira.",
                    "A próxima reunião será na qaurta-feira.",
                ),
                (
                    "Deixei as chaves na mesa da cozinha às seis.",
                    "Deixei as chaves na mesa da cosinha às seis.",
                ),
            ],
            Self::French => &[
                (
                    "Les clés sont dans le tiroir.",
                    "Les cles sont dans le tiroir.",
                ),
                (
                    "J'ai acheté du pain à la boulangerie.",
                    "J'ai acheté du pain à la boulangrie.",
                ),
                (
                    "Nous prendrons le train demain matin.",
                    "Nous prendrons le train deamin matin.",
                ),
                (
                    "Le spectacle commence à vingt heures.",
                    "Le spectacle comence à vingt heures.",
                ),
            ],
        }
    }
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Setup {
    Single,
    Multi,
    Both,
}

impl Setup {
    pub fn accepts(self, mode: Self) -> bool {
        self == Self::Both || self == mode
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Single => "Single display",
            Self::Multi => "Multiple displays",
            Self::Both => "Both setups",
        }
    }
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Task {
    Point,
    Read,
    Double,
    Hold,
    Drag,
    ScrollVertical,
    ScrollHorizontal,
    CopyEnglish,
    CopyPortuguese,
    CopyFrench,
    Edit,
    Tap,
    DoubleTap,
    TouchHold,
    TouchDrag,
    Swipe,
    Pan,
    Pinch,
    Spread,
    RotateLeft,
    RotateRight,
    TwoFingerPan,
    Transform,
    MultiTap,
    MultiSwipe,
    EdgeSwipe,
    Dropdown,
    FocusAndType,
}

impl Task {
    pub const ALL: [Self; 28] = [
        Self::Point,
        Self::Read,
        Self::Double,
        Self::Hold,
        Self::Drag,
        Self::ScrollVertical,
        Self::ScrollHorizontal,
        Self::CopyEnglish,
        Self::CopyPortuguese,
        Self::CopyFrench,
        Self::Edit,
        Self::Tap,
        Self::DoubleTap,
        Self::TouchHold,
        Self::TouchDrag,
        Self::Swipe,
        Self::Pan,
        Self::Pinch,
        Self::Spread,
        Self::RotateLeft,
        Self::RotateRight,
        Self::TwoFingerPan,
        Self::Transform,
        Self::MultiTap,
        Self::MultiSwipe,
        Self::EdgeSwipe,
        Self::Dropdown,
        Self::FocusAndType,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Point => "Point and click",
            Self::Read => "Click and read",
            Self::Double => "Double-click",
            Self::Hold => "Mouse hold",
            Self::Drag => "Mouse drag and drop",
            Self::ScrollVertical => "Vertical wheel",
            Self::ScrollHorizontal => "Horizontal wheel",
            Self::CopyEnglish => "Copy English",
            Self::CopyPortuguese => "Copy Brazilian Portuguese",
            Self::CopyFrench => "Copy French",
            Self::Edit => "Correct a sentence",
            Self::Tap => "Tap",
            Self::DoubleTap => "Double-tap",
            Self::TouchHold => "Touch hold",
            Self::TouchDrag => "Touch drag and drop",
            Self::Swipe => "Flick",
            Self::Pan => "Pan and stop",
            Self::Pinch => "Pinch in",
            Self::Spread => "Spread",
            Self::RotateLeft => "Rotate left",
            Self::RotateRight => "Rotate right",
            Self::TwoFingerPan => "Two-finger pan",
            Self::Transform => "Zoom, rotate and pan",
            Self::MultiTap => "Three-finger tap",
            Self::MultiSwipe => "Three-finger swipe",
            Self::EdgeSwipe => "Edge swipe",
            Self::Dropdown => "Dropdown",
            Self::FocusAndType => "Focus and type",
        }
    }

    pub fn instruction(self) -> &'static str {
        match self {
            Self::Point => "Rest on the start marker, then click the revealed target.",
            Self::Read => "Click the target and read the result at your usual pace.",
            Self::Double => "Double-click the revealed target.",
            Self::Hold | Self::TouchHold => "Hold the target. Release when it changes color.",
            Self::Drag | Self::TouchDrag => "Drag the tile to the outlined drop zone.",
            Self::ScrollVertical => "Use the vertical wheel to find the named row, then select it.",
            Self::ScrollHorizontal => "Use the horizontal wheel or tilt to find the named tile.",
            Self::CopyEnglish | Self::CopyPortuguese | Self::CopyFrench => {
                "Copy the sentence at your usual pace, then submit it."
            }
            Self::Edit => "Edit the sentence in the field to match the prompt, then submit it.",
            Self::Tap => "Tap the target as soon as you are ready.",
            Self::DoubleTap => "Tap the target twice.",
            Self::Swipe => "Flick the card toward the arrow.",
            Self::Pan => "Slide the card into the outline and let go.",
            Self::Pinch => "Pinch two fingers toward each other to shrink the tile.",
            Self::Spread => "Spread two fingers apart to expand the tile.",
            Self::RotateLeft => "Rotate the tile counterclockwise with two fingers.",
            Self::RotateRight => "Rotate the tile clockwise with two fingers.",
            Self::TwoFingerPan => "Use two fingers to move the tile into the outline.",
            Self::Transform => "Move, rotate and resize the tile to match the outline.",
            Self::MultiTap => "Land three fingers together, then lift them.",
            Self::MultiSwipe => "Swipe three fingers toward the arrow.",
            Self::EdgeSwipe => "Swipe inward from the target near the edge.",
            Self::Dropdown => "Open the menu and select the requested option.",
            Self::FocusAndType => {
                "Focus the field with the prompted input, then copy the sentence."
            }
        }
    }

    pub fn mouse(self) -> bool {
        matches!(
            self,
            Self::Point
                | Self::Read
                | Self::Double
                | Self::Hold
                | Self::Drag
                | Self::ScrollVertical
                | Self::ScrollHorizontal
        )
    }
    pub fn touch(self) -> bool {
        self.fingers() > 0
    }
    pub fn typing(self) -> bool {
        matches!(
            self,
            Self::CopyEnglish
                | Self::CopyPortuguese
                | Self::CopyFrench
                | Self::Edit
                | Self::FocusAndType
        )
    }
    pub fn needs_home(self) -> bool {
        matches!(self, Self::Point | Self::Read | Self::Double)
    }
    pub fn two_finger(self) -> bool {
        self.fingers() == 2
    }

    pub fn fingers(self) -> u16 {
        match self {
            Self::Tap
            | Self::DoubleTap
            | Self::TouchHold
            | Self::TouchDrag
            | Self::Swipe
            | Self::Pan
            | Self::EdgeSwipe => 1,
            Self::Pinch
            | Self::Spread
            | Self::RotateLeft
            | Self::RotateRight
            | Self::TwoFingerPan
            | Self::Transform => 2,
            Self::MultiTap | Self::MultiSwipe => 3,
            _ => 0,
        }
    }

    fn quota(self, setup: Setup) -> usize {
        match self {
            Self::Point => {
                if setup == Setup::Single {
                    150
                } else {
                    60
                }
            }
            Self::Read => 12,
            Self::Drag | Self::ScrollVertical | Self::ScrollHorizontal => 20,
            Self::Double | Self::Hold => 8,
            Self::CopyEnglish | Self::CopyPortuguese | Self::CopyFrench => 22,
            Self::Edit => 8,
            Self::Tap => 30,
            Self::DoubleTap => 6,
            Self::Dropdown => 12,
            Self::FocusAndType => 8,
            _ => 5,
        }
    }
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Options {
    pub setup: Setup,
    pub tasks: BTreeSet<Task>,
    /// Selected display device IDs keyed by layout. An empty map uses the default selection.
    pub displays: BTreeMap<String, BTreeSet<String>>,
}

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Condition {
    pub task: Task,
    pub from: usize,
    pub to: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requirement {
    pub condition: Condition,
    pub total: usize,
    pub recognized: usize,
    pub zones: bool,
}

#[derive(Debug, Clone, Copy)]
pub enum RequirementWarning {
    IncompatibleDisplay(Task),
    NoSharedRoute { from: usize, to: usize },
}

pub fn requirements(layout: &Layout, options: &Options) -> (Vec<Requirement>, Vec<String>) {
    let mut unavailable = Vec::new();
    let required = requirements_with_warnings(layout, options, |warning| {
        unavailable.push(match warning {
            RequirementWarning::IncompatibleDisplay(task) => {
                format!("{} needs a compatible display", task.label())
            }
            RequirementWarning::NoSharedRoute { from, to } => {
                format!("Display {} → {} has no shared route", from + 1, to + 1)
            }
        });
    });
    (required, unavailable)
}

pub fn requirements_with_warnings(
    layout: &Layout,
    options: &Options,
    mut warn: impl FnMut(RequirementWarning),
) -> Vec<Requirement> {
    let mut required = Vec::new();
    let selection = options.displays.get(&layout.key());
    let active: Vec<_> = layout
        .displays
        .iter()
        .enumerate()
        .filter_map(|(index, display)| {
            selection
                .is_none_or(|selection| selection.contains(&display.device))
                .then_some(index)
        })
        .collect();
    for &task in &options.tasks {
        if task.mouse() || task.touch() {
            let mut available = false;
            for &display in &active {
                if task.touch()
                    && layout.displays[display]
                        .touch_area(task.fingers())
                        .is_none()
                {
                    continue;
                }
                available = true;
                let total = task.quota(layout.mode());
                required.push(Requirement {
                    condition: Condition {
                        task,
                        from: display,
                        to: display,
                    },
                    total,
                    recognized: total * 2 / 3,
                    zones: matches!(task, Task::Tap | Task::Point),
                });
            }
            if !available {
                warn(RequirementWarning::IncompatibleDisplay(task));
            }
            if matches!(task, Task::Point | Task::Drag) && active.len() > 1 {
                for &from in &active {
                    for &to in &active {
                        if from == to {
                            continue;
                        }
                        if !layout.reachable(from, to) {
                            if task == Task::Point {
                                warn(RequirementWarning::NoSharedRoute { from, to });
                            }
                            continue;
                        }
                        let total = if task == Task::Point { 30 } else { 10 };
                        required.push(Requirement {
                            condition: Condition { task, from, to },
                            total,
                            recognized: if task == Task::Point { 20 } else { 6 },
                            zones: false,
                        });
                    }
                }
            }
        } else if let Some(&display) = active.first() {
            let total = task.quota(layout.mode());
            required.push(Requirement {
                condition: Condition {
                    task,
                    from: display,
                    to: display,
                },
                total,
                recognized: if task.typing() {
                    total / 2
                } else {
                    total * 2 / 3
                },
                zones: false,
            });
        }
    }
    required
}

#[derive(Debug, Clone, Default)]
pub struct Counts {
    pub usable: usize,
    pub recognized: usize,
    pub starts: [usize; 9],
    pub targets: [usize; 9],
    pub sizes: [usize; 3],
    pub variations: [usize; 4],
}

impl Counts {
    pub fn remaining(&self, requirement: &Requirement) -> usize {
        let total = requirement.total.saturating_sub(self.usable);
        let recognized = requirement.recognized.saturating_sub(self.recognized);
        let zones = if requirement.zones {
            let targets: usize = self
                .targets
                .iter()
                .map(|&count| 3usize.saturating_sub(count))
                .sum();
            let starts = if requirement.condition.task == Task::Point {
                self.starts
                    .iter()
                    .map(|&count| 3usize.saturating_sub(count))
                    .sum()
            } else {
                0
            };
            targets
                .max(starts)
                .max(self.sizes.iter().filter(|&&count| count == 0).count())
        } else {
            0
        };
        let variants = if matches!(
            requirement.condition.task,
            Task::Dropdown | Task::FocusAndType
        ) {
            self.variations[..3]
                .iter()
                .filter(|&&count| count == 0)
                .count()
        } else {
            0
        };
        total.max(recognized).max(zones).max(variants)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trial {
    pub seed: u64,
    pub condition: Condition,
    pub start: Point,
    pub target: Rect,
    pub requested_end: Point,
    pub target_dip: i32,
    pub start_zone: usize,
    pub target_zone: usize,
    pub size_class: usize,
    pub variant: usize,
    pub lead_us: u64,
    pub hold_us: u64,
    pub follow_us: u64,
    pub prompt: String,
    pub initial_text: String,
    pub requested_scale: f64,
    pub requested_rotation: f64,
}

const ENGLISH: &[&str] = &[
    "The blue kite landed behind the fence.",
    "Meet me near the station at 8:15.",
    "Three tiny boats crossed the lake.",
    "I packed two apples, a book, and a sweater.",
    "Would you like coffee or a glass of water?",
    "Turn left after the second traffic light.",
    "We found 12 shells along the beach.",
    "A quiet walk is a good way to start the day.",
    "The careful gardener watered every plant.",
    "Please put the receipt in the small envelope.",
    "It's easier to see the stars after the rain.",
    "I wrote a short note before leaving for lunch.",
];
const PORTUGUESE: &[&str] = &[
    "O café está pronto às oito horas.",
    "Você pode fechar a janela, por favor?",
    "A criança encontrou um lápis azul.",
    "Na terça-feira, saímos às 9:30.",
    "O coração da cidade fica perto da estação.",
    "Não esqueça de trazer água e pão.",
    "A reunião mudou para o próximo sábado.",
    "Qual é o preço de três maçãs?",
    "O céu ficou cinzento depois do almoço.",
    "Enviei a mensagem ontem à noite.",
    "A exposição começa no mês que vem.",
    "João comprou açúcar, limão e hortelã.",
];
const FRENCH: &[&str] = &[
    "Le café est prêt depuis huit heures.",
    "Nous avons rendez-vous à la gare à 9 h 30.",
    "La fillette a trouvé un crayon bleu.",
    "Où as-tu mis les clés de la maison ?",
    "Le garçon a acheté des pommes et du pain.",
    "L'exposition ouvre mercredi prochain.",
    "Après la pluie, l'air était plus frais.",
    "Il reste douze places pour le concert.",
    "Ma sœur prépare le dîner ce soir.",
    "Pourriez-vous fermer la fenêtre ?",
    "Écris ton adresse au dos de l'enveloppe.",
    "Les pêcheurs sont rentrés avant l'orage.",
];
pub const MENU_ITEMS: &[&str] = &[
    "Apricot",
    "Banana",
    "Cherry",
    "Dragon fruit",
    "Guava",
    "Kiwi",
    "Lime",
    "Mango",
    "Nectarine",
    "Pear",
    "Plum",
    "Quince",
    "Raspberry",
    "Tangerine",
    "Watermelon",
];

impl Trial {
    pub fn new(layout: &Layout, condition: Condition, counts: &Counts, seed: u64) -> Self {
        Self::with_edit_language(layout, condition, counts, seed, TypingLanguage::English)
    }

    pub fn with_edit_language(
        layout: &Layout,
        condition: Condition,
        counts: &Counts,
        seed: u64,
        edit_language: TypingLanguage,
    ) -> Self {
        let mut rng = SmallRng::seed_from_u64(seed);
        let home = &layout.displays[condition.from];
        let display = &layout.displays[condition.to];
        let task = condition.task;
        let area = display
            .touch_area(task.fingers())
            .filter(|_| task.touch())
            .unwrap_or(display.bounds);
        let src = if task.touch() { area } else { home.bounds };
        let mut start_zone = least(&counts.starts, &mut rng);
        let mut target_zone = least(&counts.targets, &mut rng);
        let size_class = least(&counts.sizes, &mut rng);
        let variant = least(&counts.variations, &mut rng);
        let dip = if task.two_finger() || matches!(task, Task::MultiTap | Task::MultiSwipe) {
            [116, 146, 176][size_class]
        } else {
            [34, 54, 82][size_class]
        };
        let size = display
            .px(dip)
            .min(area.width().min(area.height()) / 4)
            .max(4);
        let margin = if task.two_finger() {
            size * 3 / 4
        } else {
            size / 2 + 2
        };
        let mut start = src.sample(start_zone, home.px(20), &mut rng);
        let mut center = area.sample(target_zone, margin, &mut rng);
        if let Some((vertical, border, low, high)) = layout.seam(condition.from, condition.to) {
            let shared = rng.random_range(low..high);
            let source_reach = rng.random_range(1..=4);
            let target_reach = rng.random_range(1..=4);
            if vertical {
                let dir = if src.left < area.left { 1 } else { -1 };
                start = src.clip_point(Point {
                    x: border - dir * (home.px(28) + src.width() * source_reach / 10),
                    y: shared,
                });
                center = inset(area, margin).clip_point(Point {
                    x: border + dir * (display.px(28) + area.width() * target_reach / 10),
                    y: shared,
                });
            } else {
                let dir = if src.top < area.top { 1 } else { -1 };
                start = src.clip_point(Point {
                    x: shared,
                    y: border - dir * (home.px(28) + src.height() * source_reach / 10),
                });
                center = inset(area, margin).clip_point(Point {
                    x: shared,
                    y: border + dir * (display.px(28) + area.height() * target_reach / 10),
                });
            }
        } else if task == Task::EdgeSwipe {
            center.x = if variant.is_multiple_of(2) {
                area.left + margin
            } else {
                area.right - margin - 1
            };
        }
        if condition.from == condition.to && start.distance(center) < f64::from(home.px(90)) {
            // Preserve full-screen coverage while leaving room for a legible movement.
            for alternate in 0..9 {
                let candidate = src.sample((start_zone + alternate) % 9, home.px(20), &mut rng);
                if candidate.distance(center) >= f64::from(home.px(90)) {
                    start = candidate;
                    break;
                }
            }
        }
        start_zone = src.zone(start);
        target_zone = area.zone(center);
        let destination = if matches!(task, Task::Drag | Task::TouchDrag) {
            center
        } else {
            let direction = if center.x < area.center().x { 1 } else { -1 };
            let distance = display.px(if task.two_finger() {
                dip + 10
            } else {
                dip + 85
            });
            inset(area, margin).clip_point(Point {
                x: center.x + direction * distance,
                y: center.y,
            })
        };
        let (scale, rotation) = match task {
            Task::Pinch => (0.64, 0.0),
            Task::Spread => (1.58, 0.0),
            Task::RotateLeft => (1.0, -38.0),
            Task::RotateRight => (1.0, 38.0),
            Task::Transform => (
                1.36,
                if variant.is_multiple_of(2) {
                    -30.0
                } else {
                    30.0
                },
            ),
            _ => (1.0, 0.0),
        };
        let target = if task == Task::TouchDrag {
            Rect::centered(start, size, size)
        } else {
            Rect::centered(center, size, size)
        };
        let (prompt, initial_text) = match task {
            Task::CopyEnglish | Task::FocusAndType => {
                (ENGLISH[rng.random_range(0..ENGLISH.len())], "")
            }
            Task::CopyPortuguese => (PORTUGUESE[rng.random_range(0..PORTUGUESE.len())], ""),
            Task::CopyFrench => (FRENCH[rng.random_range(0..FRENCH.len())], ""),
            Task::Edit => {
                let examples = edit_language.corrections();
                examples[rng.random_range(0..examples.len())]
            }
            Task::Dropdown | Task::ScrollHorizontal | Task::ScrollVertical => {
                (MENU_ITEMS[rng.random_range(6..MENU_ITEMS.len())], "")
            }
            Task::Read => (
                [
                    "The harbor light is green.",
                    "The parcel is ready to collect.",
                    "The next train leaves at 8:20.",
                ][variant % 3],
                "",
            ),
            _ => ("", ""),
        };
        Self {
            seed,
            condition,
            start,
            target,
            requested_end: destination,
            target_dip: dip,
            start_zone,
            target_zone,
            size_class,
            variant,
            lead_us: rng.random_range(450_000..1_050_000),
            hold_us: rng.random_range(650_000..1_350_000),
            follow_us: rng.random_range(650_000..1_300_000),
            prompt: prompt.into(),
            initial_text: initial_text.into(),
            requested_scale: scale,
            requested_rotation: rotation,
        }
    }
}

fn inset(rect: Rect, distance: i32) -> Rect {
    let d = distance.min((rect.width().min(rect.height()) - 1) / 2);
    Rect {
        left: rect.left + d,
        top: rect.top + d,
        right: rect.right - d,
        bottom: rect.bottom - d,
    }
}

fn least(values: &[usize], rng: &mut SmallRng) -> usize {
    let minimum = values.iter().min().copied().unwrap_or_default();
    let choices: Vec<_> = values
        .iter()
        .enumerate()
        .filter_map(|(i, &count)| (count == minimum).then_some(i))
        .collect();
    choices[rng.random_range(0..choices.len())]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Recognized,
    Miss,
    Interrupted,
    Invalid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Summary {
    pub trial_id: String,
    pub session_id: String,
    pub layout_key: String,
    pub trial: Trial,
    pub started_us: u64,
    pub cue_us: Option<u64>,
    pub finished_us: u64,
    pub status: Status,
    pub practice: bool,
    pub outcome: String,
    pub events_dropped: usize,
}

impl Summary {
    pub fn usable(&self) -> bool {
        !self.practice
            && self.cue_us.is_some()
            && self.events_dropped == 0
            && matches!(self.status, Status::Recognized | Status::Miss)
    }
}

pub fn counts(
    summaries: &[Summary],
    matches_layout: impl Fn(&str) -> bool,
) -> BTreeMap<Condition, Counts> {
    let mut counts = BTreeMap::<_, Counts>::new();
    let mut seen = BTreeSet::new();
    for summary in summaries {
        if !matches_layout(&summary.layout_key)
            || !summary.usable()
            || !seen.insert(&summary.trial_id)
        {
            continue;
        }
        let trial = &summary.trial;
        let entry = counts.entry(trial.condition).or_default();
        entry.usable += 1;
        entry.recognized += usize::from(summary.status == Status::Recognized);
        entry.starts[trial.start_zone] += 1;
        entry.targets[trial.target_zone] += 1;
        entry.sizes[trial.size_class] += 1;
        entry.variations[trial.variant] += 1;
    }
    counts
}

pub fn level_name(level: usize) -> &'static str {
    [
        "First Light",
        "Wayfinder",
        "Clear Skies",
        "High Tide",
        "Night Shift",
        "Open Horizon",
    ][(level - 1) % 6]
}
