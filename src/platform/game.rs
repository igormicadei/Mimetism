use super::win::{self, Clock};
use crate::{
    model::{Display, Layout, MENU_ITEMS, Point, Rect, Status, Task, Trial},
    storage::Event,
    training,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use windows_sys::Win32::UI::{
    Input::{KeyboardAndMouse::*, Pointer::*, *},
    WindowsAndMessaging::*,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Home,
    Lead(u64),
    RenderCue,
    Play,
    Observe(u64),
    Coast,
    Ending(u64),
    Complete,
}

pub use crate::model::MouseButton as Button;

const HOME_DWELL_US: u64 = 350_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Mouse,
    Touch,
    Keys,
    Prefix,
    Any,
}

impl Method {
    fn instruction_label(self) -> &'static str {
        super::localize::text(
            self.label(),
            match self {
                Self::Mouse => "o mouse",
                Self::Touch => "o toque",
                Self::Keys => "as teclas de seta",
                Self::Prefix => "as primeiras letras da opção",
                Self::Any => "qualquer entrada",
            },
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mouse => "mouse",
            Self::Touch => "touch",
            Self::Keys => "arrow keys",
            Self::Prefix => "type-ahead",
            Self::Any => "any input",
        }
    }
}

#[derive(Default)]
pub struct Devices {
    pub raw: HashMap<usize, usize>,
    pub touch: HashMap<usize, usize>,
}

#[derive(Debug, Clone, Copy)]
pub struct Motion {
    pub center: Point,
    pub scale: f64,
    pub angle: f64,
}

impl Motion {
    pub fn new(center: Point) -> Self {
        Self {
            center,
            scale: 1.0,
            angle: 0.0,
        }
    }
}

struct Contact {
    first: Point,
    current: Point,
    recent: VecDeque<(u64, Point)>,
}

impl Contact {
    fn update(&mut self, at: u64, position: Point) {
        self.current = position;
        self.recent.push_back((at, position));
        while self.recent.len() > 2
            && self
                .recent
                .front()
                .is_some_and(|(old, _)| at.saturating_sub(*old) > 85_000)
        {
            self.recent.pop_front();
        }
    }

    fn velocity(&self) -> [f64; 2] {
        let Some(&(first_at, first)) = self.recent.front() else {
            return [0.0; 2];
        };
        let Some(&(last_at, last)) = self.recent.back() else {
            return [0.0; 2];
        };
        if last_at <= first_at {
            return [0.0; 2];
        }
        let dt = (last_at - first_at) as f64 / 1_000.0;
        [
            f64::from(last.x - first.x) / dt,
            f64::from(last.y - first.y) / dt,
        ]
    }
}

struct Coast {
    at: u64,
    origin: Point,
    velocity: [f64; 2],
}

pub struct Round {
    pub trial: Trial,
    pub started: u64,
    pub cue: Option<u64>,
    pub phase: Phase,
    pub cursor: Point,
    pub held: bool,
    pub release_ready: bool,
    pub events: Vec<Event>,
    pub dropped: usize,
    pub outcome: Option<(Status, String)>,
    pub held_since: Option<u64>,
    pub tail_from: Option<Point>,
    pub menu_open: bool,
    pub menu_highlight: usize,
    pub menu_first: usize,
    pub scroll_px: f64,
    pub method: Method,
    pub focus_method: Option<Method>,
    pub text_state: Option<(String, u32, u32)>,
    pub transform: Motion,
    pub result_rect: Option<Rect>,
    pub practice: bool,
    release_presented: bool,
    coast: Option<Coast>,
    mouse_press: Point,
    menu_presented: bool,
    button_started: bool,
    mouse_taps: u8,
    touch_taps: u8,
    previous_tap: Option<(u64, Point)>,
    home_since: Option<u64>,
    contacts: BTreeMap<(usize, u32), Contact>,
    seen_frames: HashSet<(usize, u32, u32)>,
    max_contacts: usize,
    contact_started: u64,
    contact_start: Option<Point>,
    touch_source: Option<usize>,
    initial_pair: Option<(Point, Point)>,
    keys: HashSet<(usize, u16, u16, u16)>,
    prefix: String,
    prefix_at: u64,
    menu_method: Method,
    menu_scroll_start: Option<Point>,
    scroll_start: usize,
    last_display: Option<usize>,
    scroll_used: bool,
    drag_exceeded: bool,
}

impl Round {
    pub fn new(
        trial: Trial,
        display: &Display,
        started: u64,
        cursor: Point,
        practice: bool,
    ) -> Self {
        let phase = if trial.condition.task.needs_home() {
            Phase::Home
        } else {
            Phase::Lead(started + trial.lead_us)
        };
        let method = match (trial.condition.task, trial.variant) {
            (Task::Dropdown, 0) | (Task::FocusAndType, 0) => Method::Mouse,
            (Task::Dropdown, 1) | (Task::FocusAndType, 1) => Method::Keys,
            (Task::Dropdown, 2) => Method::Prefix,
            (Task::Dropdown, 3) | (Task::FocusAndType, 2) if display.touch_area(1).is_some() => {
                Method::Touch
            }
            _ => Method::Any,
        };
        let transform = Motion::new(trial.target.center());
        let mut round = Self {
            trial,
            started,
            cue: None,
            phase,
            cursor,
            events: Vec::new(),
            dropped: 0,
            outcome: None,
            held: false,
            release_ready: false,
            held_since: None,
            tail_from: None,
            menu_open: false,
            menu_highlight: 0,
            menu_first: 0,
            scroll_px: 0.0,
            method,
            focus_method: None,
            text_state: None,
            transform,
            result_rect: None,
            practice,
            release_presented: false,
            coast: None,
            mouse_press: cursor,
            menu_presented: false,
            button_started: false,
            mouse_taps: 0,
            touch_taps: 0,
            previous_tap: None,
            home_since: None,
            contacts: BTreeMap::new(),
            seen_frames: HashSet::new(),
            max_contacts: 0,
            contact_started: 0,
            contact_start: None,
            touch_source: None,
            initial_pair: None,
            keys: HashSet::new(),
            prefix: String::new(),
            prefix_at: 0,
            menu_method: Method::Any,
            menu_scroll_start: None,
            scroll_start: 0,
            last_display: None,
            scroll_used: false,
            drag_exceeded: false,
        };
        round.event(
            started,
            "round_started",
            json!({ "initial_cursor": cursor, "required_method": method.label(),
            "required_button": round.button().label(), "practice": practice,
            "parking_prompted": round.parking_prompted() }),
        );
        round
    }

    pub fn task(&self) -> Task {
        self.trial.condition.task
    }

    pub fn button(&self) -> Button {
        Button::for_trial(&self.trial)
    }

    pub fn release_was_rendered(&self) -> bool {
        self.release_presented
    }

    pub fn parking_prompted(&self) -> bool {
        self.task() == Task::Read && self.trial.variant == 3
    }

    pub fn instructions(&self) -> String {
        match (self.task(), self.phase) {
            (_, Phase::Home) => tr!(
                "Rest the cursor on the start marker.",
                "Deixe o cursor sobre o marcador inicial."
            )
            .into(),
            (_, Phase::Lead(_)) => tr!("Get ready…", "Prepare-se…").into(),
            (Task::Read, Phase::Observe(_)) if self.parking_prompted() => tr!(
                "Read the result and move the cursor clear of it.",
                "Leia o resultado e tire o cursor de cima do texto."
            )
            .into(),
            (Task::Read, Phase::Observe(_)) => tr!("Read the result.", "Leia o resultado.").into(),
            (_, Phase::Observe(_)) => tr!("Round complete", "Rodada concluída").into(),
            (_, Phase::Coast) => {
                tr!("Watch where the card stops.", "Veja onde o cartão para.").into()
            }
            (_, Phase::Ending(_)) => tr!("Round complete", "Rodada concluída").into(),
            (Task::Hold | Task::TouchHold, _) if self.release_ready => {
                tr!("Release now", "Solte agora").into()
            }
            (Task::Point | Task::Hold, _) if self.button() != Button::Left => {
                trf!(
                    "{} the target with the {} mouse button.",
                    "{} o alvo com o botão {} do mouse.",
                    if self.task() == Task::Hold {
                        tr!("Hold", "Pressione")
                    } else {
                        tr!("Click", "Clique")
                    },
                    super::localize::button_label(self.button())
                )
            }
            (Task::Dropdown, _) => trf!(
                "Select {} using {}.",
                "Selecione {} usando {}.",
                super::localize::fruit(&self.trial.prompt),
                self.method.instruction_label()
            ),
            (Task::FocusAndType, _) => match self.method {
                Method::Keys => tr!(
                    "Press Tab to focus the field, then type the sentence.",
                    "Pressione Tab para ativar o campo e digite a frase."
                )
                .into(),
                Method::Touch => tr!(
                    "Tap the field, then type the sentence.",
                    "Toque no campo e digite a frase."
                )
                .into(),
                Method::Mouse => tr!(
                    "Click the field, then type the sentence.",
                    "Clique no campo e digite a frase."
                )
                .into(),
                _ => tr!(
                    "Focus the field and type the sentence.",
                    "Ative o campo e digite a frase."
                )
                .into(),
            },
            _ => super::localize::task_instruction(self.task()).into(),
        }
    }

    pub fn event(&mut self, at: u64, kind: &'static str, data: Value) {
        const MAX_EVENTS: usize = 100_000;
        if self.events.len() < MAX_EVENTS {
            self.events.push(Event {
                t_us: at,
                seq: self.events.len(),
                kind,
                data,
            });
        } else {
            self.dropped += 1;
        }
    }

    pub fn pointer_capture_changed(&mut self, at: u64, id: u32) {
        if self.phase == Phase::Complete {
            return;
        }
        self.event(at, "pointer_capture_changed", json!({ "pointer_id": id }));
        if self.contacts.keys().any(|(_, active)| *active == id) {
            self.complete(at, Status::Interrupted, "touch_capture_lost");
        }
    }

    pub fn home(&self, display: &Display) -> Rect {
        Rect::centered(self.trial.start, display.px(46), display.px(46))
    }

    pub fn awaiting_home(&self) -> bool {
        self.task().needs_home() && matches!(self.phase, Phase::Home | Phase::Lead(_))
    }

    pub fn panel(&self, display: &Display) -> Rect {
        display.exercise_panel()
    }

    pub fn play_visible(&self) -> bool {
        matches!(self.phase, Phase::RenderCue | Phase::Play | Phase::Coast)
    }

    pub fn tick(&mut self, at: u64, layout: &Layout) -> bool {
        match self.phase {
            Phase::Home => {
                if self
                    .home(&layout.displays[self.trial.condition.from])
                    .contains(self.cursor)
                {
                    let dwell = *self.home_since.get_or_insert(at);
                    if at - dwell >= HOME_DWELL_US {
                        self.phase = Phase::Lead(at + self.trial.lead_us);
                        self.event(at, "home_settled", json!({"position": self.cursor}));
                        return true;
                    }
                } else {
                    self.home_since = None;
                }
                if at - self.started >= 45_000_000 {
                    self.complete(at, Status::Interrupted, "start_marker_timeout");
                    return true;
                }
            }
            Phase::Lead(_) if self.task().needs_home() && self.home_since.is_none() => {
                self.phase = Phase::Home;
                return true;
            }
            Phase::Lead(until) if at >= until => {
                self.phase = Phase::RenderCue;
                return true;
            }
            Phase::Play => {
                if !self.release_ready
                    && self
                        .held_since
                        .is_some_and(|start| at - start >= self.trial.hold_us)
                    && matches!(self.task(), Task::Hold | Task::TouchHold)
                {
                    self.release_ready = true;
                    return true;
                }
                if self.cue.is_some_and(|cue| {
                    at - cue
                        >= if self.task().typing() {
                            120_000_000
                        } else {
                            24_000_000
                        }
                }) {
                    self.complete(at, Status::Miss, "no_completed_response");
                    return true;
                }
            }
            Phase::Observe(until) if at >= until => {
                self.event(
                    at,
                    "post_click_end",
                    json!({ "reason": "observation_elapsed", "position": self.cursor }),
                );
                self.phase = Phase::Complete;
                return true;
            }
            Phase::Ending(until) if at >= until => {
                self.phase = Phase::Complete;
                return true;
            }
            Phase::Coast => {
                let Some(coast) = &self.coast else {
                    return false;
                };
                let duration_ms = 300.0;
                let elapsed = ((at - coast.at) as f64 / 1_000.0).min(duration_ms);
                let distance = elapsed * (1.0 - elapsed / (duration_ms * 2.0));
                let display = &layout.displays[self.trial.condition.to];
                let area = display
                    .touch_area(self.task().fingers())
                    .unwrap_or(display.bounds);
                let position = area.clip_point(Point {
                    x: coast.origin.x + (coast.velocity[0] * distance).round() as i32,
                    y: coast.origin.y + (coast.velocity[1] * distance).round() as i32,
                });
                if self.transform.center != position {
                    self.transform.center = position;
                    self.event(
                        at,
                        "content_motion",
                        json!({ "position": position, "inertia": true }),
                    );
                }
                if elapsed == duration_ms {
                    self.event(at, "content_settled", json!({ "position": position }));
                    self.complete(at, Status::Recognized, "gesture_matched");
                }
                return true;
            }
            _ => {}
        }
        false
    }

    pub fn rendered(&mut self, at: u64, monitor: usize) {
        if monitor != self.trial.condition.to {
            return;
        }
        if self.phase == Phase::RenderCue {
            self.cue = Some(at);
            self.phase = Phase::Play;
            self.event(
                at,
                "cue",
                json!({ "timing_source": "gdi_paint_submitted", "display": monitor,
                "cursor": self.cursor, "target": self.trial.target, "prompt": self.trial.prompt }),
            );
        }
        if self.release_ready && !self.release_presented && self.phase == Phase::Play {
            self.release_presented = true;
            self.event(
                at,
                "release_cue",
                json!({ "timing_source": "gdi_paint_submitted" }),
            );
        }
    }

    pub fn complete(&mut self, at: u64, status: Status, outcome: &str) {
        if self.phase == Phase::Complete {
            return;
        }
        if matches!(self.phase, Phase::Observe(_)) {
            self.event(
                at,
                "post_click_end",
                json!({ "reason": outcome, "position": self.cursor }),
            );
        }
        self.event(
            at,
            "task_outcome",
            json!({ "status": status, "reason": outcome, "position": self.cursor }),
        );
        self.outcome = Some((status, outcome.to_owned()));
        self.phase = if self.task().typing() && matches!(status, Status::Miss | Status::Recognized)
        {
            Phase::Ending(at + 150_000)
        } else {
            Phase::Complete
        };
    }

    fn post_click(&mut self, at: u64, success: bool, display: &Display) {
        let status = if success {
            Status::Recognized
        } else {
            Status::Miss
        };
        let reason = if success { "hit" } else { "miss" };
        self.outcome = Some((status, reason.into()));
        self.tail_from = Some(self.cursor);
        self.phase = Phase::Observe(
            at + self.trial.follow_us
                + if self.task() == Task::Read {
                    500_000
                } else {
                    0
                },
        );
        if self.task() == Task::Read && success {
            let screen = display.bounds;
            let width = display.px(280).min(screen.width() - 8);
            let height = display.px(62).min(screen.height() - 8);
            let near = self.trial.variant.is_multiple_of(2);
            let position = if near {
                self.cursor
            } else {
                Point {
                    x: self.cursor.x + width / 2 + 12,
                    y: self.cursor.y + height + 10,
                }
            };
            let left = (position.x - width / 2).clamp(screen.left + 3, screen.right - width - 3);
            let top = (position.y - height / 2).clamp(screen.top + 3, screen.bottom - height - 3);
            self.result_rect = Some(Rect {
                left,
                top,
                right: left + width,
                bottom: top + height,
            });
            self.event(at, "result_revealed", json!({ "bounds": self.result_rect, "text": self.trial.prompt, "parking_prompted": self.parking_prompted() }));
        }
        self.event(
            at,
            "post_click_begin",
            json!({ "position": self.cursor, "result_bounds": self.result_rect, "status": status }),
        );
    }

    pub fn update_cursor(&mut self, at: u64, cursor: Point, layout: &Layout) -> bool {
        let changed = cursor != self.cursor;
        self.cursor = cursor;
        if changed
            && self.awaiting_home()
            && (self.phase == Phase::Home
                || !self
                    .home(&layout.displays[self.trial.condition.from])
                    .contains(cursor))
        {
            self.home_since = None;
        }
        let display = layout.display_at(cursor);
        if display != self.last_display {
            self.event(
                at,
                "display_transition",
                json!({ "from": self.last_display, "to": display, "position": cursor }),
            );
            self.last_display = display;
        }
        changed
    }

    pub fn raw(&mut self, at: u64, packet: RAWINPUT, layout: &Layout, devices: &mut Devices) {
        if self.phase == Phase::Complete {
            return;
        }
        let next = devices.raw.len() + 1;
        let device = if packet.header.hDevice.is_null() {
            0
        } else {
            *devices
                .raw
                .entry(packet.header.hDevice as usize)
                .or_insert(next)
        };
        if packet.header.dwType == RIM_TYPEMOUSE {
            let mouse = unsafe { packet.data.mouse };
            let cursor = win::cursor();
            let buttons = unsafe { mouse.Anonymous.Anonymous };
            self.update_cursor(at, cursor, layout);
            self.event(at, "raw_mouse", json!({ "device": device, "dx": mouse.lLastX, "dy": mouse.lLastY,
                "motion_flags": mouse.usFlags, "button_flags": buttons.usButtonFlags, "wheel_delta": buttons.usButtonData as i16,
                "cursor": cursor, "extra_info": mouse.ulExtraInformation }));
        } else if packet.header.dwType == RIM_TYPEKEYBOARD
            && (self.task().typing() || self.task() == Task::Dropdown)
        {
            let key = unsafe { packet.data.keyboard };
            let down = key.Flags as u32 & RI_KEY_BREAK == 0;
            let identity = (
                device,
                key.MakeCode,
                key.VKey,
                key.Flags & ((RI_KEY_E0 | RI_KEY_E1) as u16),
            );
            let repeated = if down {
                !self.keys.insert(identity)
            } else {
                self.keys.remove(&identity);
                false
            };
            self.event(at, "raw_key", json!({ "device": device, "scan_code": key.MakeCode, "virtual_key": key.VKey,
                "flags": key.Flags, "down": down, "repeat": repeated, "layout": win::keyboard_layout(), "modifiers": win::modifiers() }));
        }
    }

    pub fn mouse_button(
        &mut self,
        at: u64,
        button: Button,
        down: bool,
        position: Point,
        layout: &Layout,
    ) -> bool {
        if self.phase == Phase::Complete {
            return false;
        }
        self.update_cursor(at, position, layout);
        self.event(
            at,
            if down { "button_down" } else { "button_up" },
            json!({ "button": button.label(), "position": position }),
        );
        if matches!(self.phase, Phase::Observe(_)) {
            if down {
                self.complete(
                    at,
                    self.outcome.as_ref().map_or(Status::Miss, |item| item.0),
                    "next_mouse_action",
                );
            }
            return true;
        }
        if self.phase != Phase::Play {
            return false;
        }
        let display = &layout.displays[self.trial.condition.to];
        let task = self.task();
        if task == Task::Dropdown {
            return !down
                && button == Button::Left
                && self.menu_pointer(at, position, Method::Mouse, display);
        }
        if !task.mouse() || button != self.button() {
            return false;
        }
        let source = if task == Task::Drag {
            self.home(&layout.displays[self.trial.condition.from])
        } else {
            self.trial.target
        };
        if down {
            self.button_started = true;
            self.held = source.contains(position);
            self.mouse_press = position;
            if self.held && task == Task::Hold {
                self.held_since = Some(at);
            }
            if self.held && task == Task::Drag {
                self.drag_exceeded = false;
            }
            return self.held;
        }
        if !std::mem::take(&mut self.button_started) {
            return false;
        }
        let landed = std::mem::take(&mut self.held);
        let hit = landed && self.trial.target.contains(position);
        match task {
            Task::Point | Task::Read => self.post_click(at, hit, display),
            Task::Double => {
                self.mouse_taps += 1;
                let paired = self.previous_tap.is_some_and(|(last, point)| {
                    at - last <= u64::from(unsafe { GetDoubleClickTime() }) * 1_000
                        && (position.x - point.x).abs()
                            <= unsafe { GetSystemMetrics(SM_CXDOUBLECLK) } / 2
                        && (position.y - point.y).abs()
                            <= unsafe { GetSystemMetrics(SM_CYDOUBLECLK) } / 2
                });
                if self.mouse_taps >= 2 || !hit {
                    self.post_click(at, hit && paired, display);
                }
                self.previous_tap = Some((at, position));
            }
            Task::Hold => self.post_click(at, hit && self.release_presented, display),
            Task::Drag => {
                let success = landed && self.drag_exceeded && self.trial.target.contains(position);
                self.complete(
                    at,
                    if success {
                        Status::Recognized
                    } else {
                        Status::Miss
                    },
                    if success { "dropped" } else { "drop_missed" },
                );
            }
            Task::ScrollHorizontal | Task::ScrollVertical => {
                self.select_list(at, position, display)
            }
            _ => {}
        }
        true
    }

    pub fn mouse_motion(&mut self, at: u64, position: Point, layout: &Layout) -> bool {
        if self.phase == Phase::Complete {
            return false;
        }
        let changed = self.update_cursor(at, position, layout);
        if changed {
            self.event(at, "cursor", json!({ "position": position }));
        }
        if self.held && self.task() == Task::Drag {
            if !self.drag_exceeded {
                let start = self.mouse_press;
                self.drag_exceeded = (position.x - start.x).abs()
                    >= unsafe { GetSystemMetrics(SM_CXDRAG) }
                    || (position.y - start.y).abs() >= unsafe { GetSystemMetrics(SM_CYDRAG) };
                if self.drag_exceeded {
                    self.event(at, "drag_begin", json!({ "position": position }));
                }
            }
            return true;
        }
        if self.menu_open && self.task() == Task::Dropdown {
            let display = &layout.displays[self.trial.condition.to];
            if let Some(index) = self.list_index(position, display, false)
                && index != self.menu_highlight
            {
                self.menu_highlight = index;
                self.event(
                    at,
                    "option_highlighted",
                    json!({ "index": index, "method": "mouse" }),
                );
                return true;
            }
        }
        false
    }

    pub fn wheel(&mut self, at: u64, delta: i16, horizontal: bool, display: &Display) -> bool {
        if self.phase == Phase::Complete {
            return false;
        }
        self.event(
            at,
            "wheel",
            json!({ "delta": delta, "horizontal": horizontal, "position": self.cursor }),
        );
        if matches!(self.phase, Phase::Observe(_)) {
            self.complete(
                at,
                self.outcome.as_ref().map_or(Status::Miss, |item| item.0),
                "next_wheel_action",
            );
            return true;
        }
        if self.phase != Phase::Play {
            return false;
        }
        if self.task() == Task::Dropdown && self.menu_open && !horizontal {
            self.menu_first = (self.menu_first as i32 - i32::from(delta).signum())
                .clamp(0, (MENU_ITEMS.len() - 5) as i32) as usize;
            self.event(
                at,
                "menu_scroll",
                json!({ "first_visible": self.menu_first, "method": "wheel" }),
            );
            return true;
        }
        if self.task()
            == if horizontal {
                Task::ScrollHorizontal
            } else {
                Task::ScrollVertical
            }
        {
            let row = self.row_size(display, horizontal);
            self.scroll_px = training::scroll_offset(
                self.scroll_px,
                delta,
                horizontal,
                row,
                (MENU_ITEMS.len() - 4) as f64 * f64::from(row),
            );
            self.scroll_used = true;
            self.event(
                at,
                "content_offset",
                json!({ "pixels": self.scroll_px, "horizontal": horizontal }),
            );
            return true;
        }
        false
    }

    pub fn row_size(&self, display: &Display, horizontal: bool) -> i32 {
        if horizontal {
            (self.panel(display).width() - display.px(26)) / 4
        } else {
            display.px(41)
        }
    }

    pub fn list_bounds(&self, display: &Display, horizontal: bool) -> Rect {
        training::list_bounds(display, horizontal)
    }

    fn list_index(&self, position: Point, display: &Display, horizontal: bool) -> Option<usize> {
        let bounds = self.list_bounds(display, horizontal);
        if !bounds.contains(position) {
            return None;
        }
        let offset = if self.task() == Task::Dropdown {
            self.menu_first as i32 * self.row_size(display, false)
        } else {
            self.scroll_px as i32
        };
        let coord = if horizontal {
            position.x - bounds.left
        } else {
            position.y - bounds.top
        };
        let row = ((coord + offset) / self.row_size(display, horizontal)) as usize;
        (row < MENU_ITEMS.len()).then_some(row)
    }

    fn select_list(&mut self, at: u64, position: Point, display: &Display) {
        if let Some(index) =
            self.list_index(position, display, self.task() == Task::ScrollHorizontal)
        {
            let picked = MENU_ITEMS[index];
            self.event(
                at,
                "item_selected",
                json!({ "label": picked, "scroll_offset_px": self.scroll_px }),
            );
            let matched = self.scroll_used && picked == self.trial.prompt;
            self.complete(
                at,
                if matched {
                    Status::Recognized
                } else {
                    Status::Miss
                },
                if matched { "matched_row" } else { "wrong_row" },
            );
        }
    }

    pub fn menu_pointer(
        &mut self,
        at: u64,
        position: Point,
        method: Method,
        display: &Display,
    ) -> bool {
        let panel = self.panel(display);
        if !self.menu_open {
            if !panel.contains(position) {
                return false;
            }
            self.open_menu(at, method);
            return true;
        }
        if let Some(index) = self.list_index(position, display, false) {
            self.menu_highlight = index;
            self.choose(at, method);
            return true;
        }
        false
    }

    fn open_menu(&mut self, at: u64, method: Method) {
        self.menu_open = true;
        self.event(
            at,
            "menu_open_requested",
            json!({ "method": method.label() }),
        );
    }

    pub fn menu_rendered(&mut self, at: u64) {
        if self.menu_open && !self.menu_presented {
            self.menu_presented = true;
            self.event(
                at,
                "menu_presented",
                json!({ "timing_source": "gdi_paint_submitted" }),
            );
        }
    }

    pub fn menu_key(&mut self, at: u64, key: usize) -> bool {
        if self.phase != Phase::Play || self.task() != Task::Dropdown {
            return false;
        }
        if key == VK_RETURN as usize || key == VK_SPACE as usize && !self.menu_open {
            if self.menu_open {
                self.choose(at, self.menu_method);
            } else {
                self.open_menu(at, Method::Keys);
            }
            return true;
        }
        if key != VK_UP as usize
            && key != VK_DOWN as usize
            && key != VK_HOME as usize
            && key != VK_END as usize
        {
            return false;
        }
        if !self.menu_open {
            self.open_menu(at, Method::Keys);
        }
        self.menu_method = Method::Keys;
        self.menu_highlight = match key as u16 {
            VK_UP => self.menu_highlight.saturating_sub(1),
            VK_DOWN => (self.menu_highlight + 1).min(MENU_ITEMS.len() - 1),
            VK_HOME => 0,
            _ => MENU_ITEMS.len() - 1,
        };
        self.keep_highlight_visible();
        self.event(
            at,
            "option_highlighted",
            json!({ "index": self.menu_highlight, "method": self.menu_method.label() }),
        );
        true
    }

    pub fn menu_char(&mut self, at: u64, unicode: u16) -> bool {
        let Some(character) =
            char::from_u32(u32::from(unicode)).filter(|character| character.is_alphabetic())
        else {
            return false;
        };
        if self.phase != Phase::Play || self.task() != Task::Dropdown {
            return false;
        }
        if !self.menu_open {
            self.open_menu(at, Method::Prefix);
        }
        if at - self.prefix_at > 1_100_000 {
            self.prefix.clear();
        }
        self.prefix.extend(character.to_lowercase());
        self.prefix_at = at;
        self.menu_method = Method::Prefix;
        if let Some(index) = MENU_ITEMS.iter().position(|item| {
            super::localize::fruit(item)
                .to_lowercase()
                .starts_with(&self.prefix)
        }) {
            self.menu_highlight = index;
            self.keep_highlight_visible();
        }
        self.event(
            at,
            "type_ahead",
            json!({ "prefix": self.prefix, "index": self.menu_highlight }),
        );
        true
    }

    fn keep_highlight_visible(&mut self) {
        if self.menu_highlight < self.menu_first {
            self.menu_first = self.menu_highlight;
        }
        if self.menu_highlight >= self.menu_first + 5 {
            self.menu_first = self.menu_highlight + 1 - 5;
        }
    }

    fn choose(&mut self, at: u64, method: Method) {
        let selected = MENU_ITEMS[self.menu_highlight];
        let right_method = self.method == Method::Any || self.method == method;
        self.event(at, "option_selected", json!({ "label": selected, "method": method.label(), "requested_method": self.method.label() }));
        let success = right_method && selected == self.trial.prompt;
        self.complete(
            at,
            if success {
                Status::Recognized
            } else {
                Status::Miss
            },
            if success {
                "matched_option"
            } else if !right_method {
                "unexpected_method"
            } else {
                "wrong_option"
            },
        );
    }

    pub fn edit(&mut self, at: u64, value: String, start: u32, end: u32) {
        if self.phase != Phase::Play
            || self
                .text_state
                .as_ref()
                .is_some_and(|old| old.0 == value && old.1 == start && old.2 == end)
        {
            return;
        }
        let previous = self.text_state.replace((value.clone(), start, end));
        let changed = previous.as_ref().is_none_or(|old| old.0 != value);
        self.event(
            at,
            if changed { "text_edit" } else { "caret" },
            json!({ "text": value, "selection_utf16": [start, end] }),
        );
    }

    pub fn submit_text(&mut self, at: u64, value: String) {
        if self.phase != Phase::Play || !self.task().typing() {
            return;
        }
        let method_ok = self.task() != Task::FocusAndType
            || self.method == Method::Any
            || self.focus_method == Some(self.method);
        let success = method_ok && value == self.trial.prompt;
        self.event(at, "text_submitted", json!({ "text": value, "expected": self.trial.prompt,
            "focus_method": self.focus_method.map(Method::label), "matched": value == self.trial.prompt }));
        self.complete(
            at,
            if success {
                Status::Recognized
            } else {
                Status::Miss
            },
            if success {
                "matched_text"
            } else if !method_ok {
                "unexpected_focus_method"
            } else {
                "text_differs"
            },
        );
    }

    pub fn touch(
        &mut self,
        receipt: u64,
        clock: Clock,
        infos: Vec<POINTER_TOUCH_INFO>,
        lost: bool,
        layout: &Layout,
        devices: &Devices,
    ) -> bool {
        if self.phase == Phase::Complete {
            return false;
        }
        if lost {
            self.dropped += 1;
            self.event(
                receipt,
                "touch_history_gap",
                json!({ "reason": "pointer_history_unavailable_or_truncated" }),
            );
        }
        let mut changed = false;
        for frame in infos.chunk_by(|left, right| {
            left.pointerInfo.frameId == right.pointerInfo.frameId
                && left.pointerInfo.sourceDevice == right.pointerInfo.sourceDevice
        }) {
            let info = &frame[0].pointerInfo;
            let device = devices.touch.get(&(info.sourceDevice as usize)).copied();
            let source = device.map_or(0, |id| id + 1);
            let mut updates = Vec::new();
            for contact in frame {
                let pointer = contact.pointerInfo;
                if !self
                    .seen_frames
                    .insert((source, pointer.frameId, pointer.pointerId))
                {
                    continue;
                }
                let area = (contact.touchMask & TOUCH_MASK_CONTACTAREA != 0).then(|| {
                    (
                        win::rect(contact.rcContactRaw),
                        win::rect(contact.rcContact),
                    )
                });
                let pressure =
                    (contact.touchMask & TOUCH_MASK_PRESSURE != 0).then_some(contact.pressure);
                let orientation = (contact.touchMask & TOUCH_MASK_ORIENTATION != 0)
                    .then_some(contact.orientation);
                updates.push(json!({ "id": pointer.pointerId, "flags": pointer.pointerFlags,
                    "position_raw": win::point(pointer.ptPixelLocationRaw), "position_predicted": win::point(pointer.ptPixelLocation),
                    "contact_area": area, "pressure": pressure, "orientation": orientation,
                    "os_time_ms": pointer.dwTime, "qpc_ticks": pointer.PerformanceCount,
                    "input_us": (pointer.PerformanceCount != 0).then(|| clock.stamp(pointer.PerformanceCount as i64)) }));
            }
            if updates.is_empty() {
                continue;
            }
            self.event(
                receipt,
                "touch_frame",
                json!({ "device": device, "frame_id": info.frameId, "contacts": updates }),
            );
            if self.phase != Phase::Play || !self.task().touch() && self.task() != Task::Dropdown {
                continue;
            }
            let frame_at = if info.PerformanceCount > 0 {
                clock
                    .stamp(info.PerformanceCount as i64)
                    .clamp(self.cue.unwrap_or(0), receipt)
            } else {
                receipt
            };
            let display = &layout.displays[self.trial.condition.to];
            if self.task() == Task::Dropdown {
                changed |= self.touch_menu(receipt, frame, display);
                continue;
            }
            if !device.is_some_and(|id| {
                display
                    .digitizers
                    .iter()
                    .any(|digitizer| digitizer.index == id)
            }) {
                continue;
            }
            changed |= self.gesture(frame_at, receipt, frame, source, display);
            if self.phase == Phase::Complete {
                break;
            }
        }
        changed
    }

    fn touch_menu(&mut self, at: u64, frame: &[POINTER_TOUCH_INFO], display: &Display) -> bool {
        for contact in frame
            .iter()
            .filter(|contact| contact.pointerInfo.pointerFlags & POINTER_FLAG_PRIMARY != 0)
        {
            let pointer = contact.pointerInfo;
            let p = win::point(pointer.ptPixelLocationRaw);
            if pointer.pointerFlags & POINTER_FLAG_DOWN != 0 {
                self.menu_scroll_start = Some(p);
                self.scroll_start = self.menu_first;
            } else if pointer.pointerFlags & POINTER_FLAG_UP != 0
                && pointer.pointerFlags & POINTER_FLAG_CANCELED == 0
            {
                if self
                    .menu_scroll_start
                    .take()
                    .is_some_and(|start| start.distance(p) < f64::from(display.px(18)))
                {
                    return self.menu_pointer(at, p, Method::Touch, display);
                }
            } else if self.menu_open
                && let Some(start) = self.menu_scroll_start
            {
                let first = (self.scroll_start as i32
                    + (start.y - p.y) / self.row_size(display, false))
                .clamp(0, (MENU_ITEMS.len() - 5) as i32) as usize;
                if first != self.menu_first {
                    self.menu_first = first;
                    self.event(
                        at,
                        "menu_scroll",
                        json!({ "first_visible": first, "method": "touch" }),
                    );
                    return true;
                }
            }
        }
        false
    }

    fn gesture(
        &mut self,
        frame_at: u64,
        receipt: u64,
        frame: &[POINTER_TOUCH_INFO],
        source: usize,
        display: &Display,
    ) -> bool {
        let mut ended = Vec::new();
        if self.touch_source.is_some_and(|device| source != device) {
            return false;
        }
        for item in frame {
            let pointer = item.pointerInfo;
            let id = (source, pointer.pointerId);
            let position = win::point(pointer.ptPixelLocationRaw);
            if pointer.pointerFlags & POINTER_FLAG_CANCELED != 0 {
                if self.contacts.remove(&id).is_some() {
                    self.complete(receipt, Status::Interrupted, "touch_canceled");
                    return true;
                }
                continue;
            }
            if pointer.pointerFlags & POINTER_FLAG_DOWN != 0 && !self.contacts.contains_key(&id) {
                if self.contacts.is_empty() {
                    self.contact_started = frame_at;
                    self.contact_start = Some(position);
                    self.max_contacts = 0;
                    self.initial_pair = None;
                    self.touch_source = Some(source);
                    self.transform = Motion::new(self.trial.target.center());
                }
                self.contacts.insert(
                    id,
                    Contact {
                        first: position,
                        current: position,
                        recent: VecDeque::from([(frame_at, position)]),
                    },
                );
                if self.task() == Task::TouchHold && self.trial.target.contains(position) {
                    self.held_since = Some(frame_at);
                }
            } else if let Some(contact) = self.contacts.get_mut(&id) {
                contact.update(frame_at, position);
            }
            if pointer.pointerFlags & POINTER_FLAG_UP != 0 && self.contacts.contains_key(&id) {
                ended.push(id);
            }
        }
        self.max_contacts = self.max_contacts.max(self.contacts.len());
        self.held = !self.contacts.is_empty();
        let task = self.task();
        if task.two_finger() && self.contacts.len() >= 2 {
            let mut contacts = self.contacts.values();
            let first = contacts.next().unwrap();
            let second = contacts.next().unwrap();
            let (a, b) = *self
                .initial_pair
                .get_or_insert((first.current, second.current));
            let initial = a.distance(b);
            if initial > f64::from(display.px(10)) {
                let was = center(a, b);
                let now = center(first.current, second.current);
                let base = self.trial.target.center();
                self.transform = Motion {
                    center: Point {
                        x: base.x + now.x - was.x,
                        y: base.y + now.y - was.y,
                    },
                    scale: (first.current.distance(second.current) / initial).clamp(0.2, 4.0),
                    angle: (angle(first.current, second.current) - angle(a, b) + 540.0) % 360.0
                        - 180.0,
                };
            }
        } else if !task.two_finger()
            && let Some(first) = self.contacts.values().next()
        {
            let base = self.trial.target.center();
            self.transform.center = Point {
                x: base.x + first.current.x - first.first.x,
                y: base.y + first.current.y - first.first.y,
            };
        }
        let landing = self.contact_start.unwrap_or_default();
        let release = ended
            .last()
            .and_then(|id| self.contacts.get(id))
            .map(|contact| (contact.current, contact.velocity()));
        for id in ended {
            self.contacts.remove(&id);
        }
        if let Some((end, velocity)) = release
            && self.contacts.is_empty()
        {
            self.held = false;
            self.touch_source = None;
            self.finish_gesture(frame_at, receipt, landing, end, velocity, display);
        }
        true
    }

    fn finish_gesture(
        &mut self,
        frame_at: u64,
        receipt: u64,
        landing: Point,
        end: Point,
        velocity: [f64; 2],
        display: &Display,
    ) {
        let transform = self.transform;
        let millis = (frame_at.saturating_sub(self.contact_started) as f64 / 1_000.0).max(1.0);
        let movement = landing.distance(end);
        let tap = self.trial.target.contains(landing)
            && self.trial.target.contains(end)
            && movement < f64::from(display.px(25));
        let moved = transform.center.distance(self.trial.requested_end) < f64::from(display.px(57));
        let expected_dx = self.trial.requested_end.x - self.trial.target.center().x;
        let swipe = (end.x - landing.x).signum() == expected_dx.signum()
            && movement > f64::from(display.px(58));
        let scale_ok = (transform.scale - self.trial.requested_scale).abs() < 0.24;
        let rotation_ok = (transform.angle - self.trial.requested_rotation).abs() < 17.0;
        let task = self.task();
        let success = match task {
            Task::Tap => tap,
            Task::TouchHold => tap && self.release_presented,
            Task::DoubleTap => {
                self.touch_taps += 1;
                if self.touch_taps == 1 && tap {
                    self.previous_tap = Some((frame_at, end));
                    return;
                }
                tap && self.previous_tap.is_some_and(|(before, p)| {
                    frame_at - before <= 650_000 && p.distance(end) < f64::from(display.px(44))
                })
            }
            Task::TouchDrag => self.trial.target.contains(landing) && moved,
            Task::Swipe | Task::EdgeSwipe | Task::MultiSwipe => swipe && millis < 1_250.0,
            Task::Pan | Task::TwoFingerPan => moved,
            Task::Pinch | Task::Spread => scale_ok,
            Task::RotateLeft | Task::RotateRight => rotation_ok,
            Task::Transform => moved && scale_ok && rotation_ok,
            Task::MultiTap => movement < f64::from(display.px(95)) && millis < 900.0,
            _ => false,
        } && self.max_contacts == task.fingers() as usize;
        self.event(receipt, "gesture_result", json!({ "contact_count": self.max_contacts, "center": transform.center,
            "scale": transform.scale, "angle": transform.angle, "start": landing, "end": end,
            "duration_ms": millis, "mean_speed_px_per_ms": movement / millis, "release_velocity_px_per_ms": velocity,
            "recognized": success }));
        if success && matches!(task, Task::Swipe | Task::MultiSwipe | Task::EdgeSwipe) {
            self.coast = Some(Coast {
                at: receipt,
                origin: transform.center,
                velocity,
            });
            self.phase = Phase::Coast;
        } else {
            self.event(receipt, "content_settled", json!({ "position": transform.center, "scale": transform.scale, "angle": transform.angle }));
            self.complete(
                receipt,
                if success {
                    Status::Recognized
                } else {
                    Status::Miss
                },
                if success {
                    "gesture_matched"
                } else {
                    "gesture_missed"
                },
            );
        }
    }
}

fn center(a: Point, b: Point) -> Point {
    Point {
        x: a.x + (b.x - a.x) / 2,
        y: a.y + (b.y - a.y) / 2,
    }
}

fn angle(a: Point, b: Point) -> f64 {
    f64::from(b.y - a.y)
        .atan2(f64::from(b.x - a.x))
        .to_degrees()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Condition, Counts, Digitizer};
    use windows_sys::Win32::Foundation::POINT;

    fn fixture(task: Task) -> (Layout, Round) {
        let bounds = Rect {
            left: 0,
            top: 0,
            right: 1600,
            bottom: 1000,
        };
        let display = Display {
            device: "display".into(),
            name: "Test".into(),
            bounds,
            primary: true,
            dpi: 96,
            rotation_degrees: 0,
            refresh_hz: 60,
            digitizers: vec![Digitizer {
                index: 0,
                sensor_himetric: bounds,
                screen: bounds,
                contacts: 5,
            }],
        };
        let layout = Layout {
            outputs: 1,
            displays: vec![display],
        };
        let mut trial = Trial::new(
            &layout,
            Condition {
                task,
                from: 0,
                to: 0,
            },
            &Counts::default(),
            5,
        );
        trial.target = Rect::centered(Point { x: 800, y: 500 }, 160, 160);
        trial.variant = 0;
        let mut round = Round::new(trial, &layout.displays[0], 0, Point { x: 1, y: 1 }, false);
        round.phase = Phase::RenderCue;
        round.rendered(100, 0);
        (layout, round)
    }

    #[test]
    fn mouse_start_waits_for_a_still_cursor_and_restarts_if_it_leaves() {
        let (layout, template) = fixture(Task::Point);
        let start = template.trial.start;
        let lead = template.trial.lead_us;
        let mut round = Round::new(template.trial, &layout.displays[0], 0, start, false);
        round.tick(0, &layout);
        for at in [100_000, 200_000, 300_000, 400_000] {
            let cursor = Point {
                x: start.x + (at / 100_000) as i32,
                y: start.y,
            };
            round.update_cursor(at, cursor, &layout);
            assert!(!round.tick(at, &layout));
            assert_eq!(round.phase, Phase::Home);
        }
        assert!(!round.tick(400_000 + HOME_DWELL_US - 1, &layout));
        assert!(round.tick(400_000 + HOME_DWELL_US, &layout));
        assert!(matches!(round.phase, Phase::Lead(_)));
        let left_at = 400_000 + HOME_DWELL_US + 1;
        let outside = Point {
            x: start.x + 90,
            y: start.y,
        };
        round.update_cursor(left_at, outside, &layout);
        assert!(round.tick(left_at + lead, &layout));
        assert_eq!(round.phase, Phase::Home);
        let returned_at = left_at + lead + 1;
        round.update_cursor(returned_at, start, &layout);
        round.tick(returned_at, &layout);
        round.tick(returned_at + HOME_DWELL_US, &layout);
        round.tick(returned_at + HOME_DWELL_US + lead, &layout);
        assert_eq!(round.phase, Phase::RenderCue);
    }

    #[test]
    fn correction_uses_brazilian_portuguese_and_accepts_the_corrected_sentence() {
        use crate::model::TypingLanguage;

        let (layout, template) = fixture(Task::Edit);
        for seed in 0..16 {
            let trial = Trial::with_edit_language(
                &layout,
                template.trial.condition,
                &Counts::default(),
                seed,
                TypingLanguage::BrazilianPortuguese,
            );
            assert!(!trial.prompt.is_ascii());
            assert_ne!(trial.prompt, trial.initial_text);
            assert_eq!(
                trial.prompt.split_whitespace().count(),
                trial.initial_text.split_whitespace().count()
            );
            let prompt = trial.prompt.clone();
            let mut round = Round::new(trial, &layout.displays[0], 0, Point::default(), true);
            round.phase = Phase::RenderCue;
            round.rendered(100, 0);
            round.submit_text(1_000, prompt);
            assert_eq!(round.outcome.unwrap().0, Status::Recognized);
        }
    }

    #[test]
    fn mouse_observes_motion_after_a_successful_click() {
        let (layout, mut round) = fixture(Task::Point);
        let target = round.trial.target.center();
        round.mouse_button(1000, Button::Left, true, target, &layout);
        round.mouse_button(1100, Button::Left, false, target, &layout);
        let Phase::Observe(until) = round.phase else {
            panic!("Expected post-click recording");
        };
        let parked = Point {
            x: target.x + 56,
            y: target.y + 14,
        };
        round.mouse_motion(1300, parked, &layout);
        round.tick(until, &layout);
        assert_eq!(round.phase, Phase::Complete);
        assert_eq!(round.outcome.unwrap().0, Status::Recognized);
        assert!(
            round
                .events
                .iter()
                .any(|event| event.kind == "post_click_begin")
        );
        assert!(
            round
                .events
                .iter()
                .any(|event| event.kind == "cursor" && event.t_us == 1300)
        );
        assert!(
            round
                .events
                .iter()
                .any(|event| event.kind == "post_click_end"
                    && event.data["position"] == json!(parked))
        );
    }

    #[test]
    fn spread_keeps_whole_touch_frames_and_recognizes_staggered_lifts() {
        let (layout, mut round) = fixture(Task::Spread);
        let feed = |round: &mut Round, frame: u32, points: &[(u32, i32, u32)]| {
            let contacts = points
                .iter()
                .map(|&(id, x, flags)| {
                    let position = POINT { x, y: 500 };
                    let info = POINTER_INFO {
                        pointerId: id,
                        frameId: frame,
                        pointerFlags: flags,
                        sourceDevice: 1usize as _,
                        ptPixelLocation: position,
                        ptPixelLocationRaw: position,
                        ..Default::default()
                    };
                    POINTER_TOUCH_INFO {
                        pointerInfo: info,
                        ..Default::default()
                    }
                })
                .collect();
            let devices = Devices {
                raw: HashMap::new(),
                touch: HashMap::from([(1, 0)]),
            };
            round.touch(
                u64::from(frame) * 1000,
                Clock {
                    origin: 0,
                    frequency: 1_000_000,
                },
                contacts,
                false,
                &layout,
                &devices,
            );
        };
        feed(&mut round, 1, &[(11, 770, POINTER_FLAG_DOWN)]);
        feed(
            &mut round,
            2,
            &[(11, 770, POINTER_FLAG_UPDATE), (12, 830, POINTER_FLAG_DOWN)],
        );
        feed(
            &mut round,
            3,
            &[
                (11, 753, POINTER_FLAG_UPDATE),
                (12, 847, POINTER_FLAG_UPDATE),
            ],
        );
        feed(
            &mut round,
            3,
            &[
                (11, 753, POINTER_FLAG_UPDATE),
                (12, 847, POINTER_FLAG_UPDATE),
            ],
        );
        feed(
            &mut round,
            4,
            &[(11, 753, POINTER_FLAG_UP), (12, 847, POINTER_FLAG_UPDATE)],
        );
        feed(&mut round, 5, &[(12, 847, POINTER_FLAG_UP)]);
        assert_eq!(
            round
                .events
                .iter()
                .filter(|event| event.kind == "touch_frame")
                .count(),
            5
        );
        assert_eq!(round.outcome.unwrap().0, Status::Recognized);
        assert!(round.contacts.is_empty());
    }
}
