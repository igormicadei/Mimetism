#[macro_use]
mod localize;
mod game;
mod keyboard_test;
mod paint;
pub(super) mod player;
pub(super) mod replay;
mod trainer;
pub(super) mod win;
mod workspace;

use crate::{
    model::{
        self, Condition, Counts, LEVEL_SIZE, Layout, Options, SCHEMA_VERSION, Setup, Status,
        Summary, Task, Trial, TypingLanguage, requirements_with_warnings,
    },
    profiles::InputDevice,
    storage::{self, Collection, Event, Manifest, Session},
};
use anyhow::{Context, Result, bail, ensure};
use game::{Button, Devices, Method, Phase, Round};
use localize::{Language, device_label, level_label, setup_label, task_label};
use rand::RngExt;
use serde_json::json;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io,
    mem::size_of,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError},
    },
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::Dialogs::*,
        Controls::{DRAWITEMSTRUCT, EM_GETSEL, EM_LIMITTEXT, EM_SETSEL, ODT_BUTTON, ODT_LISTBOX},
        HiDpi::*,
        Input::KeyboardAndMouse::*,
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};
use workspace::{Frame, MIN_WIDTH_DIP, Page};

const WINDOW_CLASS: &str = "Mimetism";
const DASHBOARD_STYLE: u32 = WS_OVERLAPPED
    | WS_CAPTION
    | WS_SYSMENU
    | WS_MINIMIZEBOX
    | WS_MAXIMIZEBOX
    | WS_THICKFRAME
    | WS_CLIPCHILDREN;
const TIMER: usize = 1;
const COLLECTION: usize = 100;
const SETUP: usize = 101;
const TASKS: usize = 102;
const DISPLAYS: usize = 103;
const START: usize = 104;
const PRACTICE: usize = 105;
const COVERAGE: usize = 106;
const EXPORT: usize = 107;
const DELETE: usize = 108;
const EXIT: usize = 109;
const OPEN_FOLDER: usize = 110;
const FULL_SCREEN: usize = 111;
const NAV_TRAIN: usize = 112;
const TRAIN_MODEL: usize = 113;
const VALIDATE_MODEL: usize = 114;
const NAV_COLLECT: usize = 115;
const NAV_INFERENCE: usize = 116;
const EXPORT_PLANS: usize = 117;
const PROFILE_DEVICE: usize = 125;
const FINE_TUNE: usize = 126;
const IMPORT_PROFILE: usize = 127;
const EXPORT_PROFILE: usize = 128;
const APP_LANGUAGE: usize = 129;
const TASK_GROUPS: usize = 120;
const TASK_GROUP_COUNT: usize = 5;
const EDIT: usize = 201;
const SUBMIT: usize = 202;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    // Native controls can request a repaint while the app is updating them.
    static CONTROL_PAINT: Cell<(u32, Page)> = const { Cell::new((96, Page::Collect)) };
}

#[derive(Default)]
struct Selector {
    nav: [HWND; 3],
    groups: [HWND; TASK_GROUP_COUNT],
    collection: HWND,
    setup: HWND,
    tasks: HWND,
    displays: HWND,
    start: HWND,
    practice: HWND,
    coverage: HWND,
    export: HWND,
    delete: HWND,
    exit: HWND,
    folder: HWND,
    full_screen: HWND,
    language: HWND,
    train_model: HWND,
    profile_device: HWND,
    fine_tune: HWND,
    import_profile: HWND,
    export_profile: HWND,
    validate_model: HWND,
    export_plans: HWND,
}

struct Job {
    summary: Summary,
    events: Arc<Vec<Event>>,
    directory: PathBuf,
    result: Option<Receiver<Result<()>>>,
}

#[derive(Default)]
struct Progress {
    current: usize,
    target: usize,
    missing: Vec<(Condition, usize)>,
    unavailable: Vec<String>,
    ready: bool,
}

struct App {
    root: PathBuf,
    _lock: File,
    main: HWND,
    selector: Selector,
    dash_font: HFONT,
    edit_font: HFONT,
    dash_dpi: u32,
    windowed_bounds: Option<(RECT, bool)>,
    page: Page,
    layout: Layout,
    screens: Vec<HWND>,
    devices: Devices,
    collection: Option<Collection>,
    collections: Vec<Manifest>,
    clock: win::Clock,
    session_id: String,
    session_dir: Option<PathBuf>,
    layout_key: String,
    active: Option<Round>,
    job: Option<Job>,
    edit: HWND,
    submit: HWND,
    rounds_left: usize,
    level_round: usize,
    active_level: usize,
    practice: bool,
    practice_next: Option<Task>,
    next_at: Option<u64>,
    previous: Option<Task>,
    paused: bool,
    topology_dirty: bool,
    note: String,
    last_input: Method,
    capture: HWND,
    current_progress: Progress,
    trainer: Option<trainer::Trainer>,
    playback: Option<replay::Run>,
    quit: bool,
}

pub fn run() -> Result<()> {
    let mut arguments = std::env::args_os().skip(1);
    let mut root = None;
    let mut train = false;
    while let Some(flag) = arguments.next() {
        if flag == "--data-dir" && root.is_none() {
            root = Some(PathBuf::from(
                arguments
                    .next()
                    .context("Supply a directory after --data-dir")?,
            ));
        } else if flag == "--train-mouse" && !train {
            train = true;
        } else {
            bail!("Usage: mimetism [--data-dir DIRECTORY] [--train-mouse]");
        }
    }
    let (root, lock) = storage::open_root(root)?;
    if train {
        return replay::train_latest(&root);
    }
    localize::set(storage::read_json(&root.join(".workspace-language.json")).unwrap_or_default());
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    register_class()?;
    let native = win::enumerate()?;
    let entries = storage::list(&root)?;
    let main = main_window(&native.layout)?;
    win::register_raw(main).context(tr!(
        "Could not enable foreground mouse and keyboard capture",
        "Não foi possível ativar a captura de mouse e teclado em primeiro plano"
    ))?;
    let clock = win::Clock::new()?;
    let layout_key = native.layout.key();
    let mut app = App {
        root,
        _lock: lock,
        main,
        selector: Selector::default(),
        dash_font: null_mut(),
        edit_font: null_mut(),
        dash_dpi: 96,
        windowed_bounds: None,
        page: Page::Collect,
        layout: native.layout,
        screens: Vec::new(),
        devices: Devices {
            raw: Default::default(),
            touch: native.touch_devices,
        },
        collection: None,
        collections: entries,
        clock,
        session_id: String::new(),
        session_dir: None,
        layout_key,
        active: None,
        job: None,
        edit: null_mut(),
        submit: null_mut(),
        rounds_left: 0,
        level_round: 0,
        active_level: 1,
        practice: false,
        practice_next: None,
        next_at: None,
        previous: None,
        paused: false,
        topology_dirty: false,
        note: String::new(),
        last_input: Method::Any,
        capture: null_mut(),
        current_progress: Progress::default(),
        trainer: None,
        playback: None,
        quit: false,
    };
    app.create_selector()?;
    app.populate_collections(if app.collections.is_empty() { 0 } else { 1 });
    app.pick_collection()?;
    APP.with(|slot| slot.replace(Some(app)));
    unsafe {
        SetTimer(main, TIMER, 15, None);
        ShowWindow(main, SW_SHOWNORMAL);
        UpdateWindow(main);
        let mut message = MSG::default();
        loop {
            let result = GetMessageW(&mut message, null_mut(), 0, 0);
            if result == 0 {
                break;
            }
            if result < 0 {
                return Err(io::Error::last_os_error().into());
            }
            let handled = with_app(|app| app.preflight(&message)).unwrap_or(false);
            if handled {
                continue;
            }
            if IsWindowVisible(main) != 0 && IsDialogMessageW(main, &message) != 0 {
                continue;
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
    APP.with(|slot| slot.replace(None));
    Ok(())
}

fn with_app<T>(operation: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|slot| {
        slot.try_borrow_mut()
            .ok()
            .and_then(|mut app| app.as_mut().map(operation))
    })
}

pub fn show_error(text: &str) {
    dialog(null_mut(), "Mimetism", text, MB_OK | MB_ICONERROR);
}

fn dialog(owner: HWND, title: &str, text: &str, flags: u32) -> i32 {
    unsafe {
        MessageBoxW(
            owner,
            win::wide(text).as_ptr(),
            win::wide(title).as_ptr(),
            flags,
        )
    }
}

fn register_class() -> Result<()> {
    let name = win::wide(WINDOW_CLASS);
    let class = WNDCLASSW {
        style: CS_DBLCLKS,
        lpfnWndProc: Some(window_proc),
        hInstance: win::instance(),
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        hIcon: unsafe { LoadIconW(null_mut(), IDI_APPLICATION) },
        lpszClassName: name.as_ptr(),
        ..Default::default()
    };
    ensure!(
        unsafe { RegisterClassW(&class) } != 0,
        "Could not register the application window"
    );
    Ok(())
}

fn main_window(layout: &Layout) -> Result<HWND> {
    let display = &layout.displays[0];
    let width = display.px(1036).min(display.bounds.width() - 16);
    let height = display.px(732).min(display.bounds.height() - 48);
    let midpoint = display.bounds.center();
    make_window(
        null_mut(),
        WINDOW_CLASS,
        "Mimetism",
        0,
        DASHBOARD_STYLE,
        model::Rect::centered(midpoint, width, height),
        0,
        1,
    )
}

#[allow(clippy::too_many_arguments)]
fn make_window(
    parent: HWND,
    class: &str,
    title: &str,
    extended: u32,
    style: u32,
    area: model::Rect,
    id: usize,
    kind: usize,
) -> Result<HWND> {
    let handle = unsafe {
        CreateWindowExW(
            extended,
            win::wide(class).as_ptr(),
            win::wide(title).as_ptr(),
            style,
            area.left,
            area.top,
            area.width(),
            area.height(),
            parent,
            id as HMENU,
            GetModuleHandleW(null()),
            kind as *const _,
        )
    };
    if handle.is_null() {
        return Err(io::Error::last_os_error()).context(tr!(
            "Could not create a window",
            "Não foi possível criar a janela"
        ));
    }
    Ok(handle)
}

fn child(parent: HWND, class: &str, title: &str, id: usize, style: u32) -> Result<HWND> {
    let extended = if class == "EDIT" { WS_EX_CLIENTEDGE } else { 0 };
    make_window(
        parent,
        class,
        title,
        extended,
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | style,
        model::Rect {
            left: 0,
            top: 0,
            right: 24,
            bottom: 24,
        },
        id,
        0,
    )
}

fn move_child(window: HWND, x: i32, y: i32, width: i32, height: i32) {
    unsafe {
        MoveWindow(window, x, y, width.max(1), height.max(1), 1);
    }
}

fn combo_add(window: HWND, value: &str) {
    win::send(window, CB_ADDSTRING, 0, win::wide(value).as_ptr() as isize);
}
fn list_add(window: HWND, value: &str) {
    win::send(window, LB_ADDSTRING, 0, win::wide(value).as_ptr() as isize);
}
fn enable(window: HWND, state: bool) {
    unsafe {
        EnableWindow(window, state.into());
    }
}

impl App {
    fn create_selector(&mut self) -> Result<()> {
        let main = self.main;
        let combo = |id| {
            child(
                main,
                "COMBOBOX",
                "",
                id,
                CBS_DROPDOWNLIST as u32 | WS_VSCROLL,
            )
        };
        let list = |id| {
            child(
                main,
                "LISTBOX",
                "",
                id,
                (LBS_MULTIPLESEL
                    | LBS_NOTIFY
                    | LBS_OWNERDRAWFIXED
                    | LBS_HASSTRINGS
                    | LBS_NOINTEGRALHEIGHT) as u32
                    | WS_VSCROLL,
            )
        };
        let button = |id| child(main, "BUTTON", "", id, BS_OWNERDRAW as u32);
        self.selector = Selector {
            nav: [
                button(NAV_COLLECT)?,
                button(NAV_TRAIN)?,
                button(NAV_INFERENCE)?,
            ],
            groups: [
                button(TASK_GROUPS)?,
                button(TASK_GROUPS + 1)?,
                button(TASK_GROUPS + 2)?,
                button(TASK_GROUPS + 3)?,
                button(TASK_GROUPS + 4)?,
            ],
            collection: combo(COLLECTION)?,
            setup: combo(SETUP)?,
            tasks: list(TASKS)?,
            displays: list(DISPLAYS)?,
            start: button(START)?,
            practice: button(PRACTICE)?,
            coverage: button(COVERAGE)?,
            export: button(EXPORT)?,
            delete: button(DELETE)?,
            exit: button(EXIT)?,
            folder: button(OPEN_FOLDER)?,
            full_screen: button(FULL_SCREEN)?,
            language: combo(APP_LANGUAGE)?,
            train_model: button(TRAIN_MODEL)?,
            profile_device: combo(PROFILE_DEVICE)?,
            fine_tune: button(FINE_TUNE)?,
            import_profile: button(IMPORT_PROFILE)?,
            export_profile: button(EXPORT_PROFILE)?,
            validate_model: button(VALIDATE_MODEL)?,
            export_plans: button(EXPORT_PLANS)?,
        };
        for language in Language::ALL {
            combo_add(self.selector.language, language.name());
        }
        win::send(
            self.selector.language,
            CB_SETCURSEL,
            localize::current() as usize,
            0,
        );
        self.localize_selector();
        self.layout_selector();
        self.refresh_workspace_controls();
        Ok(())
    }

    fn localize_selector(&self) {
        let s = &self.selector;
        for (handle, label) in s
            .nav
            .into_iter()
            .zip([Page::Collect, Page::Train, Page::Inference])
        {
            win::set_text(handle, label.label());
        }
        let groups = [
            tr!("All", "Todos"),
            "Mouse",
            tr!("Typing", "Digitar"),
            tr!("Touch", "Toque"),
            tr!("Mixed", "Mistos"),
        ];
        for (handle, label) in s.groups.into_iter().zip(groups) {
            win::set_text(handle, label);
        }
        for (handle, label) in [
            (s.practice, tr!("Practice", "Praticar")),
            (s.coverage, tr!("Coverage", "Cobertura")),
            (s.export, tr!("Export", "Exportar")),
            (s.delete, tr!("Delete", "Excluir")),
            (s.folder, tr!("Data folder", "Pasta")),
            (s.fine_tune, tr!("Fine-tune", "Ajustar perfil")),
            (s.import_profile, tr!("Import profile", "Importar perfil")),
            (s.export_profile, tr!("Export profile", "Exportar perfil")),
            (s.export_plans, tr!("Export plans…", "Exportar planos…")),
        ] {
            win::set_text(handle, label);
        }
        self.refresh_fullscreen_label();
        let device = self.profile_device();
        win::send(s.profile_device, CB_RESETCONTENT, 0, 0);
        for device in InputDevice::ALL {
            combo_add(s.profile_device, device_label(device));
        }
        win::send(s.profile_device, CB_SETCURSEL, device as usize, 0);
        win::send(s.setup, CB_RESETCONTENT, 0, 0);
        for setup in [Setup::Single, Setup::Multi, Setup::Both] {
            combo_add(s.setup, setup_label(setup));
        }
        win::send(s.tasks, LB_RESETCONTENT, 0, 0);
        for task in Task::ALL {
            list_add(s.tasks, task_label(task));
        }
    }

    fn change_language(&mut self) -> Result<()> {
        let index = win::send(self.selector.language, CB_GETCURSEL, 0, 0).max(0) as usize;
        let language = Language::ALL[index];
        if let Err(error) =
            storage::write_json(&self.root.join(".workspace-language.json"), &language)
        {
            win::send(
                self.selector.language,
                CB_SETCURSEL,
                localize::current() as usize,
                0,
            );
            return Err(error);
        }
        let collection = win::send(self.selector.collection, CB_GETCURSEL, 0, 0).max(0) as usize;
        let options = self.selected_options();
        let top = win::send(self.selector.tasks, LB_GETTOPINDEX, 0, 0).max(0) as usize;
        localize::set(language);
        self.localize_selector();
        self.populate_collections(collection);
        self.populate_options(&options);
        win::send(self.selector.tasks, LB_SETTOPINDEX, top, 0);
        self.note.clear();
        if let Some(trainer) = &mut self.trainer {
            trainer.note.clear();
        }
        self.refresh_selector();
        Ok(())
    }

    fn layout_selector(&mut self) {
        let mut bounds = RECT::default();
        unsafe {
            GetClientRect(self.main, &mut bounds);
        }
        if bounds.right < 100 || bounds.bottom < 100 {
            return;
        }
        self.dash_dpi = (unsafe { GetDpiForWindow(self.main) })
            .min((bounds.bottom * 96 / 656).max(36) as u32)
            .min((bounds.right * 96 / MIN_WIDTH_DIP).max(36) as u32);
        self.refresh_control_paint();
        if !self.dash_font.is_null() {
            unsafe {
                DeleteObject(self.dash_font);
            }
        }
        self.dash_font = paint::font(self.dash_dpi, 16, 400);
        let s = &self.selector;
        let frame = Frame::new(bounds.right, bounds.bottom, self.dash_dpi);
        let [train, tune, import, export] = frame.profile_actions();
        for list in [s.tasks, s.displays] {
            win::send(list, LB_SETITEMHEIGHT, 0, frame.px(31) as isize);
        }
        let controls = [
            (s.full_screen, frame.full_screen()),
            (s.language, frame.language()),
            (s.collection, frame.collection()),
            (s.setup, frame.setup()),
            (s.tasks, frame.tasks()),
            (s.displays, frame.displays()),
            (s.start, frame.action(0, 172)),
            (s.practice, frame.action(182, 96)),
            (s.coverage, frame.action(288, 98)),
            (s.exit, frame.exit()),
            (s.profile_device, frame.profile_device()),
            (s.train_model, train),
            (s.fine_tune, tune),
            (s.import_profile, import),
            (s.export_profile, export),
            (s.validate_model, frame.action(0, 162)),
            (s.export_plans, frame.action(172, 144)),
            (
                s.folder,
                frame.area(frame.right - 223, 598, frame.right - 135, 630),
            ),
            (
                s.export,
                frame.area(frame.right - 130, 598, frame.right - 61, 630),
            ),
            (
                s.delete,
                frame.area(frame.right - 56, 598, frame.right, 630),
            ),
        ];
        for (window, rect) in controls
            .into_iter()
            .chain(
                s.nav
                    .into_iter()
                    .enumerate()
                    .map(|(i, h)| (h, frame.nav(i))),
            )
            .chain(
                s.groups
                    .into_iter()
                    .enumerate()
                    .map(|(i, h)| (h, frame.filter(i))),
            )
        {
            if window.is_null() {
                continue;
            }
            win::send(window, WM_SETFONT, self.dash_font as usize, 1);
            move_child(window, rect.left, rect.top, rect.width(), rect.height());
        }
        // Resizing can shift the entire frame outside the system's resize region.
        self.invalidate(self.main);
    }

    fn dashboard_monitor(&self) -> Result<RECT> {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor = unsafe { MonitorFromWindow(self.main, MONITOR_DEFAULTTONEAREST) };
        if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
            return Err(io::Error::last_os_error()).context(tr!(
                "Could not find the current display",
                "Não foi possível localizar a tela atual"
            ));
        }
        Ok(info.rcMonitor)
    }

    fn set_dashboard_frame(&mut self, bounds: RECT, fullscreen: bool) -> Result<()> {
        let style = if fullscreen {
            WS_POPUP | WS_CLIPCHILDREN
        } else {
            DASHBOARD_STYLE
        };
        let previous = unsafe { GetWindowLongPtrW(self.main, GWL_STYLE) };
        let visible = previous as u32 & WS_VISIBLE;
        let z = if fullscreen && unsafe { GetForegroundWindow() } == self.main {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        let right = bounds.right - bounds.left;
        let bottom = bounds.bottom - bounds.top;
        unsafe {
            SetWindowLongPtrW(self.main, GWL_STYLE, (style | visible) as isize);
            if SetWindowPos(
                self.main,
                z,
                bounds.left,
                bounds.top,
                right,
                bottom,
                SWP_FRAMECHANGED | SWP_NOACTIVATE,
            ) == 0
            {
                let error = io::Error::last_os_error();
                SetWindowLongPtrW(self.main, GWL_STYLE, previous);
                return Err(error).context(tr!(
                    "Could not change the window mode",
                    "Não foi possível mudar o modo de exibição"
                ));
            }
        }
        self.layout_selector();
        self.invalidate(self.main);
        Ok(())
    }

    fn toggle_fullscreen(&mut self) -> Result<()> {
        if let Some((windowed, maximized)) = self.windowed_bounds {
            self.set_dashboard_frame(windowed, false)?;
            self.windowed_bounds = None;
            if maximized {
                unsafe {
                    ShowWindow(self.main, SW_MAXIMIZE);
                }
            }
        } else {
            let mut windowed = RECT::default();
            if unsafe { GetWindowRect(self.main, &mut windowed) } == 0 {
                return Err(io::Error::last_os_error()).context(tr!(
                    "Could not save the window position",
                    "Não foi possível salvar a posição da janela"
                ));
            }
            let maximized = unsafe { IsZoomed(self.main) } != 0;
            self.set_dashboard_frame(self.dashboard_monitor()?, true)?;
            self.windowed_bounds = Some((windowed, maximized));
        }
        self.refresh_fullscreen_label();
        Ok(())
    }

    fn refresh_fullscreen_label(&self) {
        win::set_text(
            self.selector.full_screen,
            if self.windowed_bounds.is_some() {
                tr!("Exit full screen  ·  F11", "Sair da tela cheia · F11")
            } else {
                tr!("Full screen  ·  F11", "Tela cheia · F11")
            },
        );
    }

    fn update_fullscreen_layer(&self, active: bool) {
        let z = if active { HWND_TOPMOST } else { HWND_NOTOPMOST };
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        unsafe {
            if self.windowed_bounds.is_some() {
                SetWindowPos(self.main, z, 0, 0, 0, 0, flags);
            }
            for &window in self.screens.iter().filter(|window| !window.is_null()) {
                SetWindowPos(window, z, 0, 0, 0, 0, flags);
            }
        }
    }

    fn populate_collections(&self, selected: usize) {
        win::send(self.selector.collection, CB_RESETCONTENT, 0, 0);
        combo_add(
            self.selector.collection,
            tr!("New collection", "Nova coleção"),
        );
        for collection in &self.collections {
            combo_add(self.selector.collection, &collection.name);
        }
        win::send(self.selector.collection, CB_SETCURSEL, selected, 0);
    }

    fn default_options(&self) -> Options {
        let touch = self
            .layout
            .displays
            .iter()
            .any(|display| display.touch_area(1).is_some());
        let tasks = Task::ALL
            .into_iter()
            .filter(|task| {
                (!task.touch() || touch)
                    && !matches!(
                        task,
                        Task::MultiSwipe
                            | Task::MultiTap
                            | Task::EdgeSwipe
                            | Task::ScrollHorizontal
                            | Task::CopyFrench
                    )
            })
            .collect();
        Options {
            setup: self.layout.mode(),
            tasks,
            displays: BTreeMap::new(),
        }
    }

    fn populate_options(&self, options: &Options) {
        let setup = match options.setup {
            Setup::Single => 0,
            Setup::Multi => 1,
            Setup::Both => 2,
        };
        win::send(self.selector.setup, CB_SETCURSEL, setup, 0);
        for (i, task) in Task::ALL.into_iter().enumerate() {
            win::send(
                self.selector.tasks,
                LB_SETSEL,
                usize::from(options.tasks.contains(&task)),
                i as isize,
            );
        }
        self.populate_displays(options);
        win::send(self.selector.tasks, LB_SETTOPINDEX, 0, 0);
    }

    fn select_group(&mut self, group: usize) {
        let defaults = self.default_options();
        let mut first = None;
        for (index, task) in Task::ALL.into_iter().enumerate() {
            let selected = match group {
                0 => defaults.tasks.contains(&task),
                1 => task.mouse(),
                2 => task.typing() && task != Task::FocusAndType,
                3 => task.touch(),
                _ => matches!(task, Task::Dropdown | Task::FocusAndType),
            };
            if selected {
                first.get_or_insert(index);
            }
            win::send(
                self.selector.tasks,
                LB_SETSEL,
                usize::from(selected),
                index as isize,
            );
        }
        let first = first.unwrap_or(0);
        win::send(self.selector.tasks, LB_SETCARETINDEX, first, 0);
        win::send(self.selector.tasks, LB_SETTOPINDEX, first, 0);
        self.refresh_selector();
    }

    fn populate_displays(&self, options: &Options) {
        win::send(self.selector.displays, LB_RESETCONTENT, 0, 0);
        let selection = options.displays.get(&self.layout_key);
        for (i, display) in self.layout.displays.iter().enumerate() {
            let size = trf!(
                "Display {} · {}×{} · {}%{}",
                "Tela {} · {}×{} · {}%{}",
                i + 1,
                display.bounds.width(),
                display.bounds.height(),
                (display.dpi * 100 + 48) / 96,
                if display.digitizers.is_empty() {
                    ""
                } else {
                    tr!(" · touch", " · toque")
                }
            );
            list_add(self.selector.displays, &size);
            win::send(
                self.selector.displays,
                LB_SETSEL,
                usize::from(selection.is_none_or(|saved| saved.contains(&display.device))),
                i as isize,
            );
        }
    }

    fn selected_options(&self) -> Options {
        let setup = match win::send(self.selector.setup, CB_GETCURSEL, 0, 0) {
            0 => Setup::Single,
            1 => Setup::Multi,
            _ => Setup::Both,
        };
        let tasks = Task::ALL
            .into_iter()
            .enumerate()
            .filter_map(|(i, task)| {
                (win::send(self.selector.tasks, LB_GETSEL, i, 0) > 0).then_some(task)
            })
            .collect();
        let selected: BTreeSet<_> = self
            .layout
            .displays
            .iter()
            .enumerate()
            .filter_map(|(i, display)| {
                (win::send(self.selector.displays, LB_GETSEL, i, 0) > 0)
                    .then_some(display.device.clone())
            })
            .collect();
        let mut displays = self
            .collection
            .as_ref()
            .map_or_else(BTreeMap::new, |collection| {
                collection.manifest.options.displays.clone()
            });
        let has_saved_selection = self
            .collection
            .as_ref()
            .is_some_and(|collection| collection.selected_displays(&self.layout).is_some());
        if has_saved_selection || selected.len() < self.layout.displays.len() {
            displays.insert(self.layout_key.clone(), selected);
        }
        Options {
            setup,
            tasks,
            displays,
        }
    }

    fn saved_options(&self) -> Options {
        let Some(collection) = &self.collection else {
            return self.default_options();
        };
        let mut options = collection.manifest.options.clone();
        if let Some(selected) = collection.selected_displays(&self.layout) {
            options
                .displays
                .insert(self.layout_key.clone(), selected.clone());
        }
        options
    }

    fn typing_languages(&self, options: &Options) -> Vec<TypingLanguage> {
        let mut languages: Vec<_> = TypingLanguage::ALL
            .into_iter()
            .filter(|language| options.tasks.contains(&language.copy_task()))
            .collect();
        if languages.is_empty() {
            languages.push(match localize::current() {
                Language::En => TypingLanguage::English,
                Language::PtBr => TypingLanguage::BrazilianPortuguese,
            });
        }
        languages
    }

    fn pick_collection(&mut self) -> Result<()> {
        let selected = win::send(self.selector.collection, CB_GETCURSEL, 0, 0).max(0) as usize;
        self.collection = if selected == 0 {
            None
        } else {
            let info = self
                .collections
                .get(selected - 1)
                .context(tr!("Collection was removed", "A coleção foi removida"))?;
            Some(Collection::open(&self.root, &info.collection_id)?)
        };
        self.session_dir = None;
        self.session_id.clear();
        self.trainer = None;
        if self.page != Page::Collect {
            self.load_selected_trainer();
        }
        let options = self.saved_options();
        self.populate_options(&options);
        self.note = self
            .collection
            .as_ref()
            .filter(|collection| !collection.warnings.is_empty())
            .map_or_else(String::new, |collection| {
                trf!(
                    "{} saved files could not be read.",
                    "Não foi possível ler {} arquivos salvos.",
                    collection.warnings.len()
                )
            });
        self.refresh_selector();
        Ok(())
    }

    fn refresh_selector(&mut self) {
        if let (Some(trainer), Some(collection)) = (&mut self.trainer, &self.collection) {
            trainer.refresh_counts(collection);
        }
        let s = &self.selector;
        let saved = self.collection.is_some();
        let can_edit = self.job.is_none();
        enable(s.setup, can_edit);
        enable(s.tasks, can_edit);
        for &button in &s.groups {
            enable(button, can_edit);
        }
        enable(s.displays, can_edit);
        enable(s.export, saved && self.job.is_none());
        let options = self.selected_options();
        self.current_progress = self.progress(&self.layout, &options);
        let can_play =
            self.current_progress.target > 0 && options.setup.accepts(self.layout.mode());
        enable(
            s.start,
            can_play || self.job.as_ref().is_some_and(|job| job.result.is_none()),
        );
        enable(s.practice, self.job.is_none() && can_play);
        let ready = self.collection_ready(&options);
        win::set_text(
            s.start,
            if self.job.is_some() {
                tr!("Retry saving", "Tentar salvar de novo")
            } else if ready {
                tr!("Keep collecting", "Continuar coleta")
            } else if saved {
                tr!("Resume collection", "Retomar coleta")
            } else {
                tr!("Start level", "Iniciar nível")
            },
        );
        win::set_text(
            s.exit,
            if ready && self.page == Page::Collect {
                tr!("Finish", "Concluir")
            } else {
                tr!("Save and exit", "Salvar e sair")
            },
        );
        self.refresh_workspace_controls();
        self.invalidate(self.main);
    }

    fn progress(&self, layout: &Layout, options: &Options) -> Progress {
        if !options.setup.accepts(layout.mode()) {
            return Progress::default();
        }
        let mut unavailable = Vec::new();
        let required = requirements_with_warnings(layout, options, |warning| {
            unavailable.push(localize::requirement_warning(warning));
        });
        let counts = self
            .collection
            .as_ref()
            .map_or_else(BTreeMap::new, |collection| collection.layout_counts(layout));
        let mut p = Progress {
            unavailable,
            ..Progress::default()
        };
        for requirement in required {
            let count = counts
                .get(&requirement.condition)
                .cloned()
                .unwrap_or_default();
            p.current += count.usable.min(requirement.total);
            p.target += requirement.total;
            let remaining = count.remaining(&requirement);
            if remaining > 0 {
                p.missing.push((requirement.condition, remaining));
            }
        }
        p.missing
            .sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        p.ready = p.target > 0 && p.missing.is_empty();
        p
    }

    fn completed_setup(&self, setup: Setup, options: &Options) -> bool {
        if self.layout.mode() == setup {
            return self.current_progress.ready;
        }
        self.collection.as_ref().is_some_and(|collection| {
            let mut examined = BTreeSet::new();
            collection.sessions.iter().rev().any(|session| {
                session.layout.mode() == setup
                    && examined.insert(session.layout_key.clone())
                    && self.progress(&session.layout, options).ready
            })
        })
    }

    fn collection_ready(&self, options: &Options) -> bool {
        match options.setup {
            Setup::Both => {
                self.completed_setup(Setup::Single, options)
                    && self.completed_setup(Setup::Multi, options)
            }
            setup => self.completed_setup(setup, options),
        }
    }

    fn total_usable(&self) -> usize {
        self.collection.as_ref().map_or(0, |collection| {
            collection.summaries.iter().filter(|s| s.usable()).count()
        })
    }

    fn level(&self) -> usize {
        self.total_usable() / LEVEL_SIZE + 1
    }

    fn condition_label(&self, condition: Condition) -> String {
        if condition.from != condition.to {
            format!(
                "{} {} → {}",
                task_label(condition.task),
                condition.from + 1,
                condition.to + 1
            )
        } else if condition.task.mouse() || condition.task.touch() {
            trf!(
                "{} · display {}",
                "{} · tela {}",
                task_label(condition.task),
                condition.to + 1
            )
        } else {
            task_label(condition.task).into()
        }
    }

    fn show_coverage(&self) {
        let options = self.selected_options();
        let p = &self.current_progress;
        let message = if options.setup.accepts(self.layout.mode()) {
            let mut lines = vec![trf!(
                "{} · {} / {} target rounds",
                "{} · {} / {} rodadas previstas",
                setup_label(self.layout.mode()),
                p.current,
                p.target
            )];
            if options.setup == Setup::Both {
                for mode in [Setup::Single, Setup::Multi] {
                    lines.push(format!(
                        "{} — {}",
                        setup_label(mode),
                        if self.completed_setup(mode, &options) {
                            tr!("ready", "concluído")
                        } else {
                            tr!("collecting", "em coleta")
                        }
                    ));
                }
            }
            let counts = self
                .collection
                .as_ref()
                .map_or_else(BTreeMap::new, |collection| {
                    collection.layout_counts(&self.layout)
                });
            for (condition, remaining) in p.missing.iter().take(12) {
                let mut line = trf!(
                    "{} · ~{} rounds left",
                    "{} · faltam cerca de {} rodadas",
                    self.condition_label(*condition),
                    remaining
                );
                if condition.from == condition.to
                    && matches!(condition.task, Task::Point | Task::Tap)
                {
                    let count = counts.get(condition).cloned().unwrap_or_default();
                    let zones = [
                        tr!("NW", "NO"),
                        "N",
                        "NE",
                        tr!("W", "O"),
                        tr!("Center", "Centro"),
                        tr!("E", "L"),
                        tr!("SW", "SO"),
                        "S",
                        tr!("SE", "SL"),
                    ];
                    let missing: Vec<_> = zones
                        .into_iter()
                        .enumerate()
                        .filter_map(|(i, name)| (count.targets[i] < 3).then_some(name))
                        .collect();
                    if !missing.is_empty() {
                        line.push_str(&format!("   [{}]", missing.join(", ")));
                    }
                }
                lines.push(line);
            }
            if p.missing.len() > 12 {
                lines.push(trf!(
                    "{} additional exercise conditions",
                    "Mais {} condições de exercício",
                    p.missing.len() - 12
                ));
            }
            lines.extend(p.unavailable.iter().take(5).cloned());
            if let Some(collection) = &self.collection {
                let mut layouts = BTreeSet::new();
                for session in collection
                    .sessions
                    .iter()
                    .rev()
                    .filter(|session| session.layout_key != self.layout_key)
                    .take(20)
                {
                    if !layouts.insert(&session.layout_key) || layouts.len() > 4 {
                        continue;
                    }
                    let previous = self.progress(&session.layout, &options);
                    let resolution: Vec<_> = session
                        .layout
                        .displays
                        .iter()
                        .map(|display| {
                            format!(
                                "{}×{} {}%",
                                display.bounds.width(),
                                display.bounds.height(),
                                display.dpi * 100 / 96
                            )
                        })
                        .collect();
                    lines.push(trf!(
                        "Saved layout · {} · {} / {}",
                        "Configuração salva · {} · {} / {}",
                        resolution.join(" + "),
                        previous.current,
                        previous.target
                    ));
                }
            }
            lines.join("\n")
        } else {
            trf!(
                "The current setup is {}. This collection is for {}.",
                "Configuração atual: {}. Configuração da coleção: {}.",
                setup_label(self.layout.mode()),
                setup_label(options.setup)
            )
        };
        dialog(
            self.main,
            tr!("Collection coverage", "Cobertura da coleção"),
            &message,
            MB_OK | MB_ICONINFORMATION,
        );
    }

    fn create_collection(&mut self, options: Options) -> Result<()> {
        let collection = Collection::create(
            &self.root,
            trf!("Collection {}", "Coleção {}", self.collections.len() + 1),
            options,
        )?;
        self.collections.insert(0, collection.manifest.clone());
        self.populate_collections(1);
        self.collection = Some(collection);
        self.session_dir = None;
        Ok(())
    }

    fn session(&mut self) -> Result<()> {
        if self.session_dir.is_some() {
            return Ok(());
        }
        let collection = self
            .collection
            .as_mut()
            .context(tr!("No collection is selected", "Selecione uma coleção"))?;
        self.clock = win::Clock::new()?;
        self.devices.raw.clear();
        self.session_id = storage::id();
        let session = Session {
            schema_version: SCHEMA_VERSION,
            collector_version: env!("CARGO_PKG_VERSION").into(),
            session_id: self.session_id.clone(),
            collection_id: collection.manifest.collection_id.clone(),
            started_unix_ms: storage::unix_ms(),
            qpc_origin: self.clock.origin,
            qpc_frequency: self.clock.frequency,
            layout_key: self.layout_key.clone(),
            layout: self.layout.clone(),
            settings: win::settings(),
        };
        self.session_dir = Some(collection.start_session(session)?);
        Ok(())
    }

    fn start(&mut self, practice: bool) -> Result<()> {
        if let Some(job) = &mut self.job {
            if job.result.is_none() {
                job.result = Some(storage::save_trial(
                    &job.directory,
                    job.summary.clone(),
                    job.events.clone(),
                ));
            }
            return Ok(());
        }
        let options = self.selected_options();
        ensure!(
            options.setup.accepts(self.layout.mode()),
            tr!(
                "Connect or enable the displays for this collection, then resume",
                "Conecte ou ative as telas desta coleção antes de retomar"
            )
        );
        let available = requirements_with_warnings(&self.layout, &options, |_| {});
        ensure!(
            !available.is_empty(),
            tr!(
                "Select at least one exercise and a compatible display",
                "Selecione pelo menos um exercício e uma tela compatível"
            )
        );
        if !practice {
            if let Some(collection) = &mut self.collection {
                collection.save_options(options)?;
            } else {
                self.create_collection(options)?;
            }
            self.session()?;
        }
        self.practice = practice;
        self.practice_next = practice.then(|| available[0].condition.task);
        self.active_level = self.level();
        self.level_round = if practice {
            0
        } else {
            self.total_usable() % LEVEL_SIZE
        };
        self.rounds_left = if practice {
            3
        } else {
            LEVEL_SIZE - self.level_round
        };
        self.paused = false;
        self.note.clear();
        let participants = available
            .iter()
            .flat_map(|entry| [entry.condition.from, entry.condition.to])
            .collect();
        self.open_screens(&participants)?;
        self.next_round()?;
        Ok(())
    }

    fn open_screens(&mut self, participants: &BTreeSet<usize>) -> Result<()> {
        self.screens = vec![null_mut(); self.layout.displays.len()];
        for (index, display) in self.layout.displays.iter().enumerate() {
            if !participants.contains(&index) {
                continue;
            }
            let window = make_window(
                null_mut(),
                WINDOW_CLASS,
                "Mimetism",
                WS_EX_TOOLWINDOW,
                WS_POPUP | WS_CLIPCHILDREN,
                display.bounds,
                0,
                index + 2,
            )?;
            self.screens[index] = window;
        }
        unsafe {
            for &window in self.screens.iter().filter(|window| !window.is_null()) {
                ShowWindow(window, SW_SHOWNOACTIVATE);
            }
            if let Some(&main) = self.screens.iter().find(|window| !window.is_null()) {
                SetForegroundWindow(main);
            }
            ShowWindow(self.main, SW_HIDE);
        }
        if self.screens.contains(&unsafe { GetForegroundWindow() }) {
            self.update_fullscreen_layer(true);
        }
        Ok(())
    }

    fn next_round(&mut self) -> Result<()> {
        if let Some(playback) = &mut self.playback {
            let index = self.level_round;
            self.level_round += 1;
            self.next_at = None;
            self.active =
                Some(playback.round(&self.layout, index, self.clock.now(), rand::random()));
            self.invalidate_screens();
            return Ok(());
        }
        let options = self.selected_options();
        let available = requirements_with_warnings(&self.layout, &options, |_| {});
        let current = self
            .collection
            .as_ref()
            .map_or_else(BTreeMap::new, |collection| {
                collection.layout_counts(&self.layout)
            });
        let empty = Counts::default();
        let mut candidates: Vec<_> = available
            .iter()
            .map(|req| {
                let count = current.get(&req.condition).unwrap_or(&empty);
                let priority = count.remaining(req) as f64 / req.total as f64;
                (
                    req.condition,
                    count,
                    priority + rand::random::<f64>() * 0.08,
                )
            })
            .collect();
        ensure!(
            !candidates.is_empty(),
            tr!(
                "There are no exercises for this setup",
                "Não há exercícios para esta configuração"
            )
        );
        let needed: BTreeSet<_> = available
            .iter()
            .filter(|req| current.get(&req.condition).unwrap_or(&empty).remaining(req) > 0)
            .map(|req| req.condition)
            .collect();
        if !needed.is_empty() && !self.practice {
            candidates.retain(|item| needed.contains(&item.0));
        }
        if candidates
            .iter()
            .any(|item| Some(item.0.task) != self.previous)
        {
            candidates.retain(|item| Some(item.0.task) != self.previous);
        }
        let chosen = if self.practice {
            let practice_index = rand::rng().random_range(0..candidates.len());
            if self.level_round == 0 {
                candidates
                    .iter()
                    .find(|item| Some(item.0.task) == self.practice_next)
                    .copied()
                    .unwrap_or(candidates[practice_index])
            } else {
                candidates[practice_index]
            }
        } else {
            candidates
                .into_iter()
                .max_by(|left, right| left.2.total_cmp(&right.2))
                .unwrap()
        };
        let seed = rand::random();
        let trial = if chosen.0.task == Task::Edit {
            let languages = self.typing_languages(&options);
            let previous_edits = if self.practice {
                self.level_round
            } else {
                chosen.1.usable
            };
            let language = languages[previous_edits % languages.len()];
            Trial::with_edit_language(&self.layout, chosen.0, chosen.1, seed, language)
        } else {
            Trial::new(&self.layout, chosen.0, chosen.1, seed)
        };
        self.previous = Some(trial.condition.task);
        self.level_round += 1;
        self.last_input = Method::Any;
        self.next_at = None;
        self.active = Some(Round::new(
            trial,
            &self.layout.displays[chosen.0.to],
            self.clock.now(),
            win::cursor(),
            self.practice,
        ));
        unsafe {
            SetFocus(self.screens[chosen.0.from]);
        }
        self.invalidate_screens();
        Ok(())
    }

    fn create_editor(&mut self) -> Result<()> {
        let Some(round) = &self.active else {
            return Ok(());
        };
        if !round.task().typing() || !self.edit.is_null() {
            return Ok(());
        }
        let index = round.trial.condition.to;
        let parent = self.screens[index];
        let display = &self.layout.displays[index];
        let panel = round.panel(display);
        let d = |n| display.px(n);
        let x = panel.left - display.bounds.left + d(15);
        let y = panel.top - display.bounds.top;
        self.edit = child(
            parent,
            "EDIT",
            &round.trial.initial_text,
            EDIT,
            ES_LEFT as u32 | ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32,
        )?;
        self.edit_font = paint::font(display.dpi, 20, 400);
        if round.task() == Task::Edit {
            ensure!(
                unsafe { SetWindowSubclass(self.edit, Some(keyboard_only_editor), 0, 0) } != 0,
                tr!(
                    "Could not set up keyboard-only editing",
                    "Não foi possível ativar a edição por teclado"
                )
            );
        } else {
            self.submit = child(
                parent,
                "BUTTON",
                tr!("Submit", "Enviar"),
                SUBMIT,
                BS_DEFPUSHBUTTON as u32,
            )?;
            win::send(self.submit, WM_SETFONT, self.edit_font as usize, 1);
            move_child(self.submit, x, y + d(227), d(124), d(42));
        }
        win::send(self.edit, WM_SETFONT, self.edit_font as usize, 1);
        win::send(self.edit, EM_LIMITTEXT, 4096, 0);
        move_child(self.edit, x, y + d(111), panel.width() - d(30), d(98));
        let caret = if round.task() == Task::Edit {
            0
        } else {
            round.trial.initial_text.encode_utf16().count()
        };
        win::send(self.edit, EM_SETSEL, caret, caret as isize);
        if round.task() != Task::FocusAndType {
            unsafe {
                SetFocus(self.edit);
            }
        }
        Ok(())
    }

    fn read_edit(&mut self) {
        if self.edit.is_null() {
            return;
        }
        if let Some(round) = &mut self.active
            && round.task().typing()
        {
            let mut start = 0u32;
            let mut end = 0u32;
            win::send(
                self.edit,
                EM_GETSEL,
                (&mut start as *mut u32) as usize,
                (&mut end as *mut u32) as isize,
            );
            round.edit(self.clock.now(), win::text(self.edit), start, end);
        }
    }

    fn submit(&mut self) {
        self.read_edit();
        if let Some(round) = &mut self.active {
            round.submit_text(self.clock.now(), win::text(self.edit));
        }
        self.invalidate_screens();
    }

    fn close_edit(&mut self) {
        unsafe {
            for handle in [self.edit, self.submit] {
                if !handle.is_null() {
                    DestroyWindow(handle);
                }
            }
            if !self.edit_font.is_null() {
                DeleteObject(self.edit_font);
            }
        }
        self.edit = null_mut();
        self.submit = null_mut();
        self.edit_font = null_mut();
    }

    fn finalize_round(&mut self) -> Result<()> {
        let Some(round) = self.active.take() else {
            return Ok(());
        };
        self.close_edit();
        if let Some(playback) = &mut self.playback {
            if round
                .outcome
                .as_ref()
                .is_some_and(|(status, _)| matches!(status, Status::Recognized | Status::Miss))
            {
                playback.record(&round, self.clock.now());
            }
            self.rounds_left = self.rounds_left.saturating_sub(1);
            self.next_at = Some(self.clock.now() + 500_000);
            return Ok(());
        }
        if round.practice {
            if self.rounds_left > 0 {
                self.rounds_left -= 1;
            }
            self.next_at = Some(self.clock.now() + 350_000);
            return Ok(());
        }
        let directory = self
            .session_dir
            .as_ref()
            .context(tr!(
                "No active session directory",
                "Não há pasta para a sessão atual"
            ))?
            .clone();
        let (status, outcome) = round
            .outcome
            .unwrap_or((Status::Interrupted, "interrupted".into()));
        let summary = Summary {
            trial_id: storage::id(),
            session_id: self.session_id.clone(),
            layout_key: self.layout_key.clone(),
            trial: round.trial,
            started_us: round.started,
            cue_us: round.cue,
            finished_us: self.clock.now(),
            status: if round.dropped > 0 && status != Status::Interrupted {
                Status::Invalid
            } else {
                status
            },
            practice: false,
            outcome,
            events_dropped: round.dropped,
        };
        let events = Arc::new(round.events);
        let result = storage::save_trial(&directory, summary.clone(), events.clone());
        self.job = Some(Job {
            summary,
            events,
            directory,
            result: Some(result),
        });
        Ok(())
    }

    fn settle_job(&mut self, blocking: bool) -> Result<bool> {
        let Some(job) = &mut self.job else {
            return Ok(true);
        };
        let Some(receiver) = &job.result else {
            return Ok(false);
        };
        let result = if blocking {
            receiver.recv().context(tr!(
                "The save worker stopped",
                "O processo de salvamento foi interrompido"
            ))?
        } else {
            match receiver.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return Ok(false),
                Err(TryRecvError::Disconnected) => Err(anyhow::anyhow!(tr!(
                    "The save worker stopped",
                    "O processo de salvamento foi interrompido"
                ))),
            }
        };
        job.result = None;
        result?;
        let Some(job) = self.job.take() else {
            return Ok(true);
        };
        if let Some(collection) = &mut self.collection {
            collection.summaries.push(job.summary);
        }
        if self.rounds_left > 0 {
            self.rounds_left -= 1;
        }
        self.next_at = Some(self.clock.now() + 350_000);
        if self.screens.is_empty() {
            self.refresh_selector();
        }
        Ok(true)
    }

    fn pause(&mut self, reason: &str) {
        if self.screens.is_empty() {
            return;
        }
        self.paused = true;
        self.rounds_left = 0;
        if let Some(round) = &mut self.active {
            if matches!(round.phase, Phase::Ending(_)) {
                round.phase = Phase::Complete;
            } else {
                round.event(self.clock.now(), "interrupted", json!({ "reason": reason }));
                round.complete(self.clock.now(), Status::Interrupted, reason);
            }
        }
        self.note = match reason {
            "focus_lost" => tr!(
                "Paused when focus changed. Resume when you are ready.",
                "A coleta pausou porque a janela perdeu o foco. Retome quando quiser."
            )
            .into(),
            "display_changed" => tr!(
                "The display setup changed. Previous progress is saved.",
                "A configuração de telas mudou. O progresso foi salvo."
            )
            .into(),
            _ => tr!(
                "Paused. Completed rounds are saved.",
                "Coleta pausada. As rodadas concluídas foram salvas."
            )
            .into(),
        };
    }

    fn close_screens(&mut self) {
        self.close_edit();
        if !self.capture.is_null() {
            unsafe {
                ReleaseCapture();
            }
            self.capture = null_mut();
        }
        self.next_at = None;
        unsafe {
            if !self.quit {
                let foreground = GetForegroundWindow();
                if foreground == self.main
                    || self.screens.contains(&foreground) && !foreground.is_null()
                {
                    ShowWindow(self.main, SW_SHOWNORMAL);
                    SetForegroundWindow(self.main);
                } else {
                    ShowWindow(self.main, SW_SHOWNOACTIVATE);
                }
            }
            for window in self.screens.drain(..).filter(|window| !window.is_null()) {
                DestroyWindow(window);
            }
        }
        self.refresh_selector();
    }

    fn request_exit(&mut self) -> Result<()> {
        self.pause("save_and_exit");
        self.finalize_round()?;
        self.finish_model_validation()?;
        loop {
            match self.settle_job(true) {
                Ok(true) => break,
                state => {
                    let details = state.err().map_or(
                        tr!(
                            "A round still needs to be saved",
                            "Ainda há uma rodada para salvar"
                        )
                        .into(),
                        |error| format!("{error:#}"),
                    );
                    if dialog(
                        self.main,
                        tr!("Save progress", "Salvar progresso"),
                        &trf!(
                            "{details}\n\nRetry saving the last round? Cancel returns to the collection.",
                            "{details}\n\nTentar salvar a última rodada novamente? Cancele para voltar à coleção."
                        ),
                        MB_RETRYCANCEL | MB_ICONWARNING,
                    ) != IDRETRY
                    {
                        self.close_screens();
                        return Ok(());
                    }
                    if let Some(job) = &mut self.job {
                        job.result = Some(storage::save_trial(
                            &job.directory,
                            job.summary.clone(),
                            job.events.clone(),
                        ));
                    }
                }
            }
        }
        self.quit = true;
        self.close_screens();
        unsafe {
            KillTimer(self.main, TIMER);
            DestroyWindow(self.main);
            PostQuitMessage(0);
        }
        Ok(())
    }

    fn tick(&mut self) -> Result<()> {
        self.poll_model_training();
        self.poll_keyboard_test()?;
        if self.topology_dirty && !self.screens.is_empty() {
            let current = win::enumerate()?;
            if self.layout.same_capture_layout(&current.layout) {
                self.devices.touch = current.touch_devices;
                self.topology_dirty = false;
            } else {
                self.pause("display_changed");
            }
        }
        let at = self.clock.now();
        if let Some(round) = &mut self.active {
            if round.awaiting_home() && self.playback.is_none() {
                round.update_cursor(at, win::cursor(), &self.layout);
            }
            let mut redraw = round.tick(at, &self.layout);
            if let Some(playback) = &mut self.playback {
                let profile = self
                    .trainer
                    .as_ref()
                    .and_then(|trainer| trainer.profile.as_ref())
                    .context(tr!(
                        "Training profile unavailable",
                        "Perfil de treino indisponível"
                    ))?;
                redraw |= playback.player.tick(profile, round, &self.layout, at)?;
            }
            let editor = round.phase == Phase::RenderCue && round.task().typing();
            let finished = round.phase == Phase::Complete;
            if editor {
                self.create_editor()?;
            }
            if redraw {
                self.invalidate_screens();
            }
            if finished {
                self.finalize_round()?;
            } else {
                self.read_edit();
            }
        }
        if self.job.is_some() {
            match self.settle_job(false) {
                Ok(true) => {}
                Ok(false) => return Ok(()),
                Err(error) => {
                    self.note = trf!(
                        "Save failed. {error:#}",
                        "Não foi possível salvar. {error:#}"
                    );
                    self.close_screens();
                    return Ok(());
                }
            }
        }
        if !self.screens.is_empty()
            && self.active.is_none()
            && (self.paused || self.next_at.is_some_and(|next| self.clock.now() >= next))
        {
            if self.rounds_left == 0 || self.paused {
                self.finish_model_validation()?;
                if self.note.is_empty() {
                    self.note = if self.practice {
                        tr!("Practice complete.", "Prática concluída.").into()
                    } else {
                        tr!(
                            "Level complete. Your rounds are saved.",
                            "Nível concluído. Suas rodadas foram salvas."
                        )
                        .into()
                    };
                }
                self.close_screens();
            } else {
                self.next_round()?;
            }
        }
        if self.topology_dirty && self.screens.is_empty() {
            self.topology_dirty = false;
            let current = win::enumerate()?;
            let layout_key = current.layout.key();
            let previous_options = (layout_key == self.layout_key).then(|| self.selected_options());
            if previous_options.is_none() {
                self.session_dir = None;
            }
            self.layout = current.layout;
            self.layout_key = layout_key;
            self.devices.touch = current.touch_devices;
            if self.windowed_bounds.is_some() && unsafe { GetForegroundWindow() } == self.main {
                self.set_dashboard_frame(self.dashboard_monitor()?, true)?;
            }
            let options = previous_options.unwrap_or_else(|| self.saved_options());
            self.populate_displays(&options);
            self.refresh_selector();
        }
        Ok(())
    }

    fn command(&mut self, id: usize, detail: usize) -> Result<()> {
        if (TASK_GROUPS..TASK_GROUPS + TASK_GROUP_COUNT).contains(&id) {
            self.select_group(id - TASK_GROUPS);
            return Ok(());
        }
        match id {
            COLLECTION if detail == CBN_SELCHANGE as usize => self.pick_collection()?,
            APP_LANGUAGE if detail == CBN_SELCHANGE as usize => self.change_language()?,
            SETUP | DISPLAYS | TASKS => self.refresh_selector(),
            START => self.start(false)?,
            PRACTICE => self.start(true)?,
            EXIT => self.request_exit()?,
            COVERAGE => self.show_coverage(),
            FULL_SCREEN if self.screens.is_empty() => self.toggle_fullscreen()?,
            NAV_COLLECT => self.navigate(Page::Collect),
            NAV_TRAIN => self.navigate(Page::Train),
            NAV_INFERENCE => self.navigate(Page::Inference),
            PROFILE_DEVICE if detail == CBN_SELCHANGE as usize => {
                self.refresh_workspace_controls();
                self.invalidate(self.main);
            }
            TRAIN_MODEL => self.start_model_training(false)?,
            FINE_TUNE => self.start_model_training(true)?,
            IMPORT_PROFILE => self.import_selected_profile()?,
            EXPORT_PROFILE => self.export_selected_profile()?,
            VALIDATE_MODEL => self.start_model_validation()?,
            EXPORT_PLANS => self.export_model_plans()?,
            OPEN_FOLDER => {
                let path = self
                    .collection
                    .as_ref()
                    .map_or(self.root.as_path(), |collection| collection.path.as_path());
                let display_path = path.to_string_lossy();
                let normal_path = display_path.strip_prefix(r"\\?\").unwrap_or(&display_path);
                std::process::Command::new("explorer.exe")
                    .arg(normal_path)
                    .spawn()?;
            }
            EXPORT if self.collection.is_some() => {
                if let Some(path) = export_path(
                    self.main,
                    &self.root,
                    "mimetism.jsonl",
                    "jsonl",
                    "JSON Lines",
                )? {
                    self.collection.as_ref().unwrap().export(&path)?;
                    self.note = tr!(
                        "Exported the collection as JSON Lines.",
                        "Coleção exportada como JSON Lines."
                    )
                    .into();
                    self.invalidate(self.main);
                }
            }
            DELETE if self.collection.is_some() => {
                let name = &self.collection.as_ref().unwrap().manifest.name;
                if dialog(
                    self.main,
                    tr!("Delete collection", "Excluir coleção"),
                    &trf!(
                        "Permanently delete {name} and its recorded trials?",
                        "Excluir permanentemente {name} e as rodadas registradas?"
                    ),
                    MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
                ) == IDYES
                {
                    self.collection.take().unwrap().delete(&self.root)?;
                    self.collections = storage::list(&self.root)?;
                    self.populate_collections(0);
                    self.pick_collection()?;
                }
            }
            SUBMIT => self.submit(),
            EDIT if detail == EN_CHANGE as usize => self.read_edit(),
            EDIT if detail == EN_SETFOCUS as usize => {
                if let Some(round) = &mut self.active
                    && round.task() == Task::FocusAndType
                    && round.phase == Phase::Play
                {
                    round.focus_method.get_or_insert(self.last_input);
                    round.event(
                        self.clock.now(),
                        "field_focused",
                        json!({ "method": self.last_input.label() }),
                    );
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn preflight(&mut self, message: &MSG) -> bool {
        if self.screens.is_empty() {
            if message.message == WM_KEYDOWN && message.wParam == VK_F11 as usize {
                if message.lParam & (1 << 30) == 0 {
                    unsafe {
                        PostMessageW(self.main, WM_COMMAND, FULL_SCREEN, 0);
                    }
                }
                return true;
            }
            return false;
        }
        let at = self.clock.now();
        if message.message == WM_KEYDOWN && message.wParam == VK_ESCAPE as usize {
            self.pause("paused_by_participant");
            return true;
        }
        if self.playback.is_some()
            && matches!(
                message.message,
                WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP | WM_KEYDOWN | WM_CHAR
            )
        {
            return true;
        }
        if matches!(
            message.message,
            WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP
        ) {
            let id = (message.wParam & 0xffff) as u32;
            if let Some((contacts, lost)) = win::touch_frames(id, message.message) {
                self.last_input = Method::Touch;
                if let Some(round) = &mut self.active
                    && round.touch(at, self.clock, contacts, lost, &self.layout, &self.devices)
                {
                    self.invalidate_screens();
                }
            }
            return false;
        }
        let Some(round) = &mut self.active else {
            return false;
        };
        if round.phase != Phase::Play {
            return false;
        }
        match message.message {
            WM_KEYDOWN => {
                self.last_input = Method::Keys;
                if round.menu_key(at, message.wParam) {
                    self.invalidate_screens();
                    return true;
                }
                if round.task().typing()
                    && message.wParam == VK_RETURN as usize
                    && (message.hwnd == self.edit || message.hwnd == self.submit)
                {
                    if message.lParam & (1 << 30) == 0 {
                        self.submit();
                    }
                    return true;
                }
                if round.task() == Task::FocusAndType
                    && message.wParam == VK_TAB as usize
                    && !self.edit.is_null()
                {
                    unsafe {
                        SetFocus(self.edit);
                    }
                    round.focus_method.get_or_insert(Method::Keys);
                    round.event(
                        at,
                        "field_focused",
                        json!({ "method": "arrow keys", "key": "Tab" }),
                    );
                    return true;
                }
                if message.hwnd == self.edit
                    && ((message.wParam == 0x56
                        && unsafe { GetKeyState(i32::from(VK_CONTROL)) } < 0)
                        || (message.wParam == VK_INSERT as usize
                            && unsafe { GetKeyState(i32::from(VK_SHIFT)) } < 0))
                {
                    return true;
                }
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
                self.last_input = if win::promoted_touch() {
                    Method::Touch
                } else {
                    Method::Mouse
                };
                if message.hwnd == self.edit && round.task() == Task::FocusAndType {
                    round.focus_method.get_or_insert(self.last_input);
                    round.event(
                        at,
                        "field_focused",
                        json!({ "method": self.last_input.label() }),
                    );
                }
            }
            WM_CHAR if round.menu_char(at, message.wParam as u16) => {
                self.invalidate_screens();
                return true;
            }
            WM_CHAR | WM_DEADCHAR if message.hwnd == self.edit => {
                round.event(at, "text_message", json!({ "utf16": message.wParam as u16, "dead_key": message.message == WM_DEADCHAR }));
            }
            WM_IME_STARTCOMPOSITION | WM_IME_COMPOSITION | WM_IME_ENDCOMPOSITION
                if message.hwnd == self.edit =>
            {
                round.event(
                    at,
                    "ime",
                    json!({ "message": message.message, "flags": message.lParam }),
                );
            }
            WM_PASTE | WM_CONTEXTMENU if message.hwnd == self.edit => return true,
            _ => {}
        }
        false
    }

    fn invalidate(&self, window: HWND) {
        unsafe {
            InvalidateRect(window, null(), 0);
        }
    }
    fn invalidate_screens(&self) {
        for &window in self.screens.iter().filter(|window| !window.is_null()) {
            self.invalidate(window);
        }
    }

    fn paint_dashboard(&self) {
        let display_status = if let [display] = self.layout.displays.as_slice() {
            trf!(
                "Single display · {}×{} · {}%",
                "Uma tela · {}×{} · {}%",
                display.bounds.width(),
                display.bounds.height(),
                (display.dpi * 100 + 48) / 96
            )
        } else {
            trf!(
                "{} active displays",
                "{} telas ativas",
                self.layout.displays.len()
            )
        };
        let trainer = self.trainer.as_ref();
        paint::draw(self.main, self.dash_dpi, |canvas| {
            let frame = Frame::new(canvas.width, canvas.height, self.dash_dpi);
            paint::shell(
                canvas,
                frame,
                self.page,
                &display_status,
                trainer.is_some_and(trainer::Trainer::is_training),
            );
            match self.page {
                Page::Collect => self.paint_collection(canvas, frame),
                Page::Train => paint::training(canvas, frame, trainer, self.profile_device()),
                Page::Inference => {
                    paint::inference(canvas, frame, trainer, &self.layout, self.profile_device())
                }
            }
        });
    }

    fn paint_collection(&self, canvas: &paint::Canvas, frame: Frame) {
        let options = self.selected_options();
        let progress = &self.current_progress;
        let ready = self.collection_ready(&options);
        let selected = options
            .displays
            .get(&self.layout_key)
            .map_or(self.layout.displays.len(), BTreeSet::len);
        let display_summary = trf!(
            "{selected} of {} displays selected\n{} saved rounds in this collection",
            "{selected} de {} telas selecionadas\n{} rodadas salvas nesta coleção",
            self.layout.displays.len(),
            self.total_usable()
        );
        let headline = if ready {
            tr!(
                "You have enough samples for initial calibration. You can stop now.",
                "Já há amostras suficientes para a calibração inicial."
            )
            .into()
        } else if !options.setup.accepts(self.layout.mode()) {
            trf!(
                "Switch Windows to {} to resume",
                "Altere a configuração do Windows para {} e retome a coleta",
                setup_label(options.setup).to_lowercase()
            )
        } else if progress.ready {
            tr!(
                "This display setup is ready",
                "Esta configuração está pronta"
            )
            .into()
        } else {
            trf!(
                "{} / {} target rounds on this layout",
                "{} / {} rodadas nesta configuração",
                progress.current,
                progress.target
            )
        };
        let mut details: Vec<_> = progress
            .missing
            .iter()
            .take(3)
            .map(|(condition, remaining)| {
                format!("{} ~{}", self.condition_label(*condition), remaining)
            })
            .collect();
        if options.setup == Setup::Both {
            details.insert(
                0,
                trf!(
                    "Single {} · Multi {}",
                    "Uma tela · {}   |   Várias telas · {}",
                    if self.completed_setup(Setup::Single, &options) {
                        tr!("ready", "concluído")
                    } else {
                        tr!("collecting", "em coleta")
                    },
                    if self.completed_setup(Setup::Multi, &options) {
                        tr!("ready", "concluído")
                    } else {
                        tr!("collecting", "em coleta")
                    }
                ),
            );
        }
        if let Some(issue) = progress.unavailable.first() {
            details.push(issue.clone());
        }
        if !self.note.is_empty() {
            details.insert(0, self.note.clone());
        }
        let details = details.join("   ·   ");
        let level = trf!(
            "Level {} · {}",
            "Nível {} · {}",
            self.level(),
            level_label(self.level())
        );
        paint::collection(
            canvas,
            frame,
            paint::Dashboard {
                level: &level,
                setup: &display_summary,
                exercise_count: options.tasks.len(),
                current: progress.current,
                goal: progress.target,
                progress: &headline,
                details: &details,
                complete: ready,
            },
        );
    }

    fn refresh_control_paint(&self) {
        CONTROL_PAINT.set((self.dash_dpi, self.page));
    }

    fn paint_screen(&mut self, window: HWND, index: usize) {
        let level = if self.playback.is_some() {
            tr!("Inference test", "Teste de inferência").into()
        } else if self.practice {
            tr!("Practice", "Prática").into()
        } else {
            trf!(
                "Level {} · {}",
                "Nível {} · {}",
                self.active_level,
                level_label(self.active_level)
            )
        };
        let Some(round) = self.active.as_mut() else {
            unsafe {
                ValidateRect(window, null());
            }
            return;
        };
        let Some(display) = self.layout.displays.get(index) else {
            unsafe {
                ValidateRect(window, null());
            }
            return;
        };
        let total = self
            .playback
            .as_ref()
            .map_or(if self.practice { 3 } else { LEVEL_SIZE }, |playback| {
                playback.conditions.len()
            });
        if paint::draw(window, display.dpi, |canvas| {
            paint::arena(
                canvas,
                round,
                display,
                index,
                &level,
                self.level_round,
                total,
            );
            if let Some(playback) = &self.playback {
                paint::replay_pointer(
                    canvas,
                    display,
                    round.cursor,
                    &playback.player.trail,
                    round.held,
                );
            }
        }) {
            let at = self.clock.now();
            round.rendered(at, index);
            if index == round.trial.condition.to {
                round.menu_rendered(at);
            }
        }
    }

    fn mouse(&mut self, window: HWND, kind: usize, message: u32, lparam: LPARAM) -> bool {
        if kind < 2 || self.active.is_none() {
            return false;
        }
        let position = win::message_point(window, lparam);
        let at = self.clock.now();
        let Some(display) = self.layout.displays.get(kind - 2) else {
            return false;
        };
        let Some(round) = &mut self.active else {
            return false;
        };
        if message == WM_LBUTTONUP
            && paint::pause_rect(display).contains(position)
            && !round.trial.target.contains(position)
            && !round.held
            && !round.home(display).contains(position)
        {
            self.pause("paused_by_participant");
            return true;
        }
        if self.playback.is_some() {
            return true;
        }
        if win::promoted_touch() {
            return false;
        }
        if message == WM_MOUSEMOVE {
            if round.mouse_motion(at, position, &self.layout) {
                self.invalidate_screens();
            }
            return true;
        }
        let Some((button, down)) = mouse_message(message) else {
            return false;
        };
        let redraw = round.mouse_button(at, button, down, position, &self.layout);
        if round.task() == Task::Drag && down && round.held {
            unsafe {
                SetCapture(window);
            }
            self.capture = window;
        }
        if !down && self.capture == window {
            self.capture = null_mut();
            unsafe {
                ReleaseCapture();
            }
        }
        if redraw {
            self.invalidate_screens();
        }
        true
    }
}

fn mouse_message(message: u32) -> Option<(Button, bool)> {
    Some(match message {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => (Button::Left, true),
        WM_LBUTTONUP => (Button::Left, false),
        WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => (Button::Right, true),
        WM_RBUTTONUP => (Button::Right, false),
        WM_MBUTTONDOWN | WM_MBUTTONDBLCLK => (Button::Middle, true),
        WM_MBUTTONUP => (Button::Middle, false),
        _ => return None,
    })
}

fn export_path(
    owner: HWND,
    root: &Path,
    filename: &str,
    extension: &str,
    label: &str,
) -> Result<Option<PathBuf>> {
    profile_file_dialog(owner, root, Some(filename), extension, label)
}

fn profile_file_dialog(
    owner: HWND,
    root: &Path,
    filename: Option<&str>,
    extension: &str,
    label: &str,
) -> Result<Option<PathBuf>> {
    let mut file = [0; 32768];
    if let Some(filename) = filename {
        let default = win::wide(filename);
        file[..default.len()].copy_from_slice(&default);
    }
    let filter = win::wide(&trf!(
        "{label} (*.{extension})\0*.{extension}\0All files (*.*)\0*.*\0",
        "{label} (*.{extension})\0*.{extension}\0Todos os arquivos (*.*)\0*.*\0"
    ));
    let extension = win::wide(extension);
    let initial = win::wide(&root.to_string_lossy());
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFile: file.as_mut_ptr(),
        nMaxFile: file.len() as u32,
        lpstrFilter: filter.as_ptr(),
        lpstrDefExt: extension.as_ptr(),
        lpstrInitialDir: initial.as_ptr(),
        Flags: OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | if filename.is_some() {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            },
        ..Default::default()
    };
    let accepted = unsafe {
        if filename.is_some() {
            GetSaveFileNameW(&mut dialog)
        } else {
            GetOpenFileNameW(&mut dialog)
        }
    };
    if accepted != 0 {
        return Ok(Some(PathBuf::from(win::from_wide(&file))));
    }
    let error = unsafe { CommDlgExtendedError() };
    ensure!(error == 0, "The file dialog returned error {error}");
    Ok(None)
}

unsafe extern "system" fn keyboard_only_editor(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    match message {
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_RBUTTONUP
        | WM_RBUTTONDBLCLK | WM_MBUTTONDOWN | WM_MBUTTONUP | WM_MBUTTONDBLCLK | WM_MOUSEMOVE
        | WM_POINTERDOWN | WM_POINTERUP | WM_POINTERUPDATE | WM_CONTEXTMENU | WM_PASTE => 0,
        _ => unsafe { DefSubclassProc(window, message, wparam, lparam) },
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        let value = unsafe { &*(lparam as *const CREATESTRUCTW) }.lpCreateParams as isize;
        unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, value);
        }
    }
    let kind = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as usize;
    if message == WM_ERASEBKGND {
        return 1;
    }
    if message == WM_DRAWITEM && kind == 1 && lparam != 0 {
        let item = unsafe { &*(lparam as *const DRAWITEMSTRUCT) };
        let (dpi, page) = CONTROL_PAINT.get();
        match (item.CtlType, item.CtlID as usize) {
            (ODT_LISTBOX, TASKS | DISPLAYS) => {
                paint::list_row(item, dpi);
                return 1;
            }
            (ODT_BUTTON, id) => {
                let style = match id {
                    NAV_COLLECT => paint::ButtonStyle::Navigation(page == Page::Collect),
                    NAV_TRAIN => paint::ButtonStyle::Navigation(page == Page::Train),
                    NAV_INFERENCE => paint::ButtonStyle::Navigation(page == Page::Inference),
                    START | TRAIN_MODEL | VALIDATE_MODEL => paint::ButtonStyle::Primary,
                    EXIT => paint::ButtonStyle::Rail,
                    id if (TASK_GROUPS..TASK_GROUPS + TASK_GROUP_COUNT).contains(&id) => {
                        paint::ButtonStyle::Filter
                    }
                    _ => paint::ButtonStyle::Secondary,
                };
                paint::owner_button(item, dpi, style);
                return 1;
            }
            _ => {}
        }
    }
    let handled = with_app(|app| -> Result<bool> {
        match message {
            WM_CLOSE => {
                app.request_exit()?;
                return Ok(true);
            }
            WM_PAINT if kind == 1 => app.paint_dashboard(),
            WM_PAINT if kind >= 2 => app.paint_screen(window, kind - 2),
            WM_COMMAND => app.command(wparam & 0xffff, (wparam >> 16) & 0xffff)?,
            WM_SIZE if kind == 1 => app.layout_selector(),
            WM_GETMINMAXINFO if kind == 1 && app.windowed_bounds.is_none() && lparam != 0 => {
                let info = unsafe { &mut *(lparam as *mut MINMAXINFO) };
                let dpi = unsafe { GetDpiForWindow(window) }.max(96) as i32;
                let monitor = app.dashboard_monitor()?;
                info.ptMinTrackSize.x = (700 * dpi / 96).min(monitor.right - monitor.left);
                info.ptMinTrackSize.y = (560 * dpi / 96).min(monitor.bottom - monitor.top);
            }
            WM_TIMER if kind == 1 && wparam == TIMER => app.tick()?,
            WM_ACTIVATEAPP => {
                app.update_fullscreen_layer(wparam != 0);
                if wparam == 0 {
                    app.pause("focus_lost");
                } else if app.screens.is_empty() && app.windowed_bounds.is_some() {
                    app.topology_dirty = true;
                }
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_DEVICECHANGE => app.topology_dirty = true,
            WM_DPICHANGED if kind == 1 => {
                if app.windowed_bounds.is_some() {
                    app.topology_dirty = true;
                    return Ok(true);
                }
                let suggested = unsafe { &*(lparam as *const RECT) };
                unsafe {
                    SetWindowPos(
                        window,
                        null_mut(),
                        suggested.left,
                        suggested.top,
                        suggested.right - suggested.left,
                        suggested.bottom - suggested.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                app.layout_selector();
            }
            WM_DPICHANGED => app.topology_dirty = true,
            WM_INPUT if kind == 1 && wparam & 0xff == 0 => {
                if let Some(round) = &mut app.active
                    && app.playback.is_none()
                {
                    let at = app.clock.now();
                    if let Some(packet) = win::raw(lparam) {
                        round.raw(at, packet, &app.layout, &mut app.devices);
                    } else {
                        round.dropped += 1;
                        round.event(at, "raw_input_failure", json!({}));
                    }
                }
                return Ok(false); // DefWindowProc releases the foreground RAWINPUT handle.
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL if kind >= 2 => {
                if let Some(round) = &mut app.active
                    && app.playback.is_none()
                {
                    let target = round.trial.condition.to;
                    if round.wheel(
                        app.clock.now(),
                        (wparam >> 16) as i16,
                        message == WM_MOUSEHWHEEL,
                        &app.layout.displays[target],
                    ) {
                        app.invalidate_screens();
                    }
                }
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN
            | WM_RBUTTONUP | WM_RBUTTONDBLCLK | WM_MBUTTONDOWN | WM_MBUTTONUP
            | WM_MBUTTONDBLCLK => return Ok(app.mouse(window, kind, message, lparam)),
            WM_CAPTURECHANGED if app.capture == window => {
                app.capture = null_mut();
                app.pause("mouse_capture_lost");
            }
            WM_POINTERCAPTURECHANGED if kind >= 2 => {
                if let Some(round) = &mut app.active {
                    round.pointer_capture_changed(app.clock.now(), wparam as u16 as u32);
                }
                return Ok(false);
            }
            _ => return Ok(false),
        }
        Ok(true)
    });
    match handled {
        Some(Ok(true)) => 0,
        Some(Err(error)) => {
            with_app(|app| {
                app.pause("runtime_error");
                app.note = format!("{error:#}");
                if app.screens.is_empty() {
                    app.refresh_selector();
                }
                dialog(app.main, "Mimetism", &app.note, MB_OK | MB_ICONWARNING);
            });
            0
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}
