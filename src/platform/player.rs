use super::win;
use crate::{
    model::{Layout, MouseButton, Point, Rect},
    scheduler::{self, Backend, Report},
    timeline::{Contact, EventKind, Key, MAX_TOUCH_CONTACTS, Timeline, TouchPhase},
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeSet,
    io,
    mem::size_of,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromPoint},
    System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler,
    },
    UI::{
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
        Input::{KeyboardAndMouse::*, Pointer::*},
        WindowsAndMessaging::*,
    },
};

static CANCELLED: AtomicBool = AtomicBool::new(false);
const LAYOUT_POLL: Duration = Duration::from_millis(250);

pub fn attach_console() {
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

pub fn live_layout() -> Result<Layout> {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    Ok(win::enumerate()?.layout)
}

pub fn play(plan: &Timeline, title: &str) -> Result<Report> {
    let _cancel = ConsoleCancel::new();
    eprintln!(
        "Focus the window titled “{title}” within 12 seconds. Ctrl+C cancels from the console."
    );
    play_controlled(plan, title, cancelled)
}

pub fn play_controlled(
    plan: &Timeline,
    title: &str,
    cancelled: impl Fn() -> bool,
) -> Result<Report> {
    plan.validate()?;
    let Some(target) = wait_for_window(title, &cancelled)? else {
        return Ok(Report {
            status: scheduler::Status::Cancelled,
            elapsed_us: 0,
            dispatches: Vec::new(),
            cleanup: Vec::new(),
            error: None,
        });
    };
    let mut player = Player::new(target, plan)?;
    scheduler::play(
        plan,
        &mut player,
        &mut NativeClock(win::Clock::new()?),
        cancelled,
    )
}

fn cancelled() -> bool {
    CANCELLED.load(Ordering::Relaxed)
}

struct ConsoleCancel(bool);

impl ConsoleCancel {
    fn new() -> Self {
        CANCELLED.store(false, Ordering::Relaxed);
        Self(unsafe { SetConsoleCtrlHandler(Some(console_control), 1) } != 0)
    }
}

impl Drop for ConsoleCancel {
    fn drop(&mut self) {
        if self.0 {
            unsafe { SetConsoleCtrlHandler(Some(console_control), 0) };
        }
    }
}

unsafe extern "system" fn console_control(signal: u32) -> windows_sys::core::BOOL {
    if matches!(signal, CTRL_C_EVENT | CTRL_BREAK_EVENT) {
        CANCELLED.store(true, Ordering::Relaxed);
        1
    } else {
        0
    }
}

fn wait_for_window(title: &str, cancelled: &impl Fn() -> bool) -> Result<Option<HWND>> {
    ensure!(
        !title.trim().is_empty(),
        "Supply the target window's exact title"
    );
    let deadline = Instant::now() + Duration::from_secs(12);
    let mut matched = std::ptr::null_mut();
    let mut since = Instant::now();
    while Instant::now() < deadline && !cancelled() {
        let window = unsafe { GetForegroundWindow() };
        if !window.is_null()
            && unsafe { IsWindowVisible(window) } != 0
            && win::text(window) == title
        {
            if matched != window {
                matched = window;
                since = Instant::now();
            }
            if since.elapsed() >= Duration::from_millis(220) {
                return Ok(Some(window));
            }
        } else {
            matched = std::ptr::null_mut();
        }
        thread::sleep(Duration::from_millis(25));
    }
    if cancelled() {
        return Ok(None);
    }
    anyhow::bail!("The window titled “{title}” did not become foreground")
}

struct NativeClock(win::Clock);

impl scheduler::Clock for NativeClock {
    fn now_us(&self) -> u64 {
        self.0.now()
    }

    fn wait_us(&mut self, us: u64) {
        thread::sleep(Duration::from_micros(us));
    }
}

struct Player<'a> {
    target: HWND,
    process_id: u32,
    thread_id: u32,
    keyboard_layout: Option<HKL>,
    layout: Option<&'a Layout>,
    next_topology_check: Instant,
    desktop: Rect,
}

impl<'a> Player<'a> {
    fn new(target: HWND, plan: &'a Timeline) -> Result<Self> {
        let layout = plan.layout.as_ref();
        if let Some(expected) = layout {
            ensure!(
                expected.same_capture_layout(&live_layout()?),
                "The saved display layout differs from the live layout. Regenerate the plan."
            );
        }
        let mut process_id = 0;
        let thread_id = unsafe { GetWindowThreadProcessId(target, &mut process_id) };
        ensure!(thread_id != 0, "The target window closed");
        let keyboard_layout = plan
            .events
            .iter()
            .any(|event| {
                matches!(
                    event.kind,
                    EventKind::Key {
                        key: Key::Scan { .. },
                        ..
                    }
                )
            })
            .then(|| unsafe { GetKeyboardLayout(thread_id) });
        let desktop = virtual_desktop();
        let mut player = Self {
            target,
            process_id,
            thread_id,
            keyboard_layout,
            layout,
            next_topology_check: Instant::now() + LAYOUT_POLL,
            desktop,
        };
        player.check()?;
        Ok(player)
    }

    fn key_code(&self, key: Key) -> Option<i32> {
        let Key::Scan { code, extended } = key else {
            return None;
        };
        let scan = u32::from(code) | if extended { 0xe000 } else { 0 };
        let vk = unsafe {
            MapVirtualKeyExW(
                scan,
                MAPVK_VSC_TO_VK_EX,
                self.keyboard_layout.unwrap_or_default(),
            )
        };
        (vk != 0).then_some(vk as i32)
    }

    fn check_point(&self, point: Point) -> Result<()> {
        let Some(layout) = self.layout else {
            return Ok(());
        };
        let index = layout
            .display_at(point)
            .context("Playback point is outside the display layout")?;
        let monitor = unsafe { MonitorFromPoint(native_point(point), MONITOR_DEFAULTTONULL) };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        ensure!(
            !monitor.is_null()
                && unsafe { GetMonitorInfoW(monitor, &mut info) } != 0
                && win::rect(info.rcMonitor) == layout.displays[index].bounds,
            "Display geometry changed at the planned input position"
        );
        Ok(())
    }

    fn check_hit(&self, point: Point) -> Result<()> {
        let window = unsafe { WindowFromPoint(native_point(point)) };
        let mut root = unsafe { GetAncestor(window, GA_ROOT) };
        while !root.is_null() {
            if root == self.target {
                return Ok(());
            }
            root = unsafe { GetWindow(root, GW_OWNER) };
        }
        anyhow::bail!(
            "Input at ({}, {}) would land outside the target window",
            point.x,
            point.y
        )
    }

    fn touch(&mut self, contacts: &[Contact], cleanup: bool) -> Result<()> {
        let native: Vec<_> = contacts.iter().map(native_contact).collect();
        let until = Instant::now() + Duration::from_millis(12);
        loop {
            if unsafe { InjectTouchInput(native.len() as u32, native.as_ptr()) } != 0 {
                return Ok(());
            }
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(ERROR_NOT_READY as i32) || Instant::now() >= until {
                return Err(error).context("InjectTouchInput rejected the frame");
            }
            thread::sleep(Duration::from_millis(1));
            if !cleanup {
                self.check()?;
            }
        }
    }
}

impl Backend for Player<'_> {
    fn prepare(&mut self, plan: &Timeline) -> Result<()> {
        let mut keys: BTreeSet<_> = [
            VK_SHIFT,
            VK_CONTROL,
            VK_MENU,
            VK_LWIN,
            VK_RWIN,
            VK_LBUTTON,
            VK_RBUTTON,
            VK_MBUTTON,
            VK_XBUTTON1,
            VK_XBUTTON2,
        ]
        .into_iter()
        .map(i32::from)
        .collect();
        let mut uses_touch = false;
        for event in &plan.events {
            match event.kind {
                EventKind::Key { key, .. } => keys.extend(self.key_code(key)),
                EventKind::TouchFrame { .. } => uses_touch = true,
                _ => {}
            }
        }
        for key in keys {
            ensure!(
                !is_down(key),
                "Release held keys and mouse buttons before playback (VK {key:#x})"
            );
        }
        if uses_touch {
            ensure!(
                unsafe { InitializeTouchInjection(MAX_TOUCH_CONTACTS as u32, TOUCH_FEEDBACK_NONE) }
                    != 0,
                "Could not initialize Windows touch injection: {}",
                io::Error::last_os_error()
            );
        }
        self.check()
    }

    fn check(&mut self) -> Result<()> {
        let mut process = 0;
        ensure!(
            unsafe {
                GetForegroundWindow() == self.target
                    && IsWindowVisible(self.target) != 0
                    && GetWindowThreadProcessId(self.target, &mut process) == self.thread_id
            } && process == self.process_id,
            "The target window lost foreground focus"
        );
        if let Some(expected) = self.keyboard_layout {
            ensure!(
                unsafe { GetKeyboardLayout(self.thread_id) } == expected,
                "The target's keyboard layout changed"
            );
        }
        if let Some(layout) = self.layout {
            ensure!(
                virtual_desktop() == self.desktop,
                "The virtual desktop changed"
            );
            if Instant::now() >= self.next_topology_check {
                ensure!(
                    layout.same_capture_layout(&live_layout()?),
                    "The display layout changed during playback"
                );
                self.next_topology_check = Instant::now() + LAYOUT_POLL;
            }
        }
        Ok(())
    }

    fn dispatch(&mut self, event: &EventKind) -> Result<()> {
        match *event {
            EventKind::MouseMove { point } => {
                self.check_point(point)?;
                let (x, y) = normalized(point, self.desktop)?;
                send(mouse_input(
                    x,
                    y,
                    0,
                    MOUSEEVENTF_MOVE
                        | MOUSEEVENTF_MOVE_NOCOALESCE
                        | MOUSEEVENTF_ABSOLUTE
                        | MOUSEEVENTF_VIRTUALDESK,
                ))
            }
            EventKind::MouseButton { button, down } => {
                if down {
                    self.check_hit(current_cursor()?)?;
                    ensure!(
                        !is_down(button_vk(button)),
                        "The planned mouse button is already held"
                    );
                }
                send(button_input(button, down))
            }
            EventKind::MouseWheel { delta, horizontal } => {
                self.check_hit(current_cursor()?)?;
                let flags = if horizontal {
                    MOUSEEVENTF_HWHEEL
                } else {
                    MOUSEEVENTF_WHEEL
                };
                send(mouse_input(0, 0, i32::from(delta) as u32, flags))
            }
            EventKind::Key { key, down } => {
                if down && let Some(vk) = self.key_code(key) {
                    ensure!(!is_down(vk), "A planned key is already held (VK {vk:#x})");
                }
                send(key_input(key, down))
            }
            EventKind::TouchFrame { ref contacts } => {
                for contact in contacts {
                    self.check_point(contact.point)?;
                    if contact.phase == TouchPhase::Down {
                        self.check_hit(contact.point)?;
                    }
                }
                self.touch(contacts, false)
            }
        }
    }

    fn release(&mut self, event: &EventKind) -> Result<()> {
        match event {
            EventKind::TouchFrame { contacts } => self.touch(contacts, true),
            _ => self.dispatch(event),
        }
    }
}

fn is_down(vk: i32) -> bool {
    (unsafe { GetAsyncKeyState(vk) }) < 0
}

pub(crate) fn current_cursor() -> Result<Point> {
    let mut point = POINT::default();
    ensure!(
        unsafe { GetCursorPos(&mut point) } != 0,
        "Could not read the current cursor position"
    );
    Ok(win::point(point))
}

fn virtual_desktop() -> Rect {
    unsafe {
        let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let top = GetSystemMetrics(SM_YVIRTUALSCREEN);
        Rect {
            left,
            top,
            right: left + GetSystemMetrics(SM_CXVIRTUALSCREEN),
            bottom: top + GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}

fn normalized(point: Point, bounds: Rect) -> Result<(i32, i32)> {
    ensure!(
        bounds.contains(point),
        "Point lies outside the virtual desktop"
    );
    let axis = |offset, size| -> Result<i32> {
        ensure!(
            size <= 65_536,
            "The virtual desktop exceeds Windows absolute input resolution"
        );
        let offset = i64::from(offset);
        let size = i64::from(size);
        Ok(((offset * 65_536 + size - 1) / size) as i32)
    };
    Ok((
        axis(point.x - bounds.left, bounds.width())?,
        axis(point.y - bounds.top, bounds.height())?,
    ))
}

fn native_point(point: Point) -> POINT {
    POINT {
        x: point.x,
        y: point.y,
    }
}

fn native_contact(contact: &Contact) -> POINTER_TOUCH_INFO {
    let flags = match contact.phase {
        TouchPhase::Down => POINTER_FLAG_DOWN | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT,
        TouchPhase::Move => POINTER_FLAG_UPDATE | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT,
        TouchPhase::Up => POINTER_FLAG_UP,
        TouchPhase::Cancel => POINTER_FLAG_UP | POINTER_FLAG_CANCELED,
    };
    let mut result = POINTER_TOUCH_INFO {
        pointerInfo: POINTER_INFO {
            pointerType: PT_TOUCH,
            pointerId: contact.id,
            pointerFlags: flags,
            ptPixelLocation: native_point(contact.point),
            ..Default::default()
        },
        ..Default::default()
    };
    if let Some(area) = contact.area {
        result.touchMask |= TOUCH_MASK_CONTACTAREA;
        result.rcContact = RECT {
            left: area.left,
            top: area.top,
            right: area.right,
            bottom: area.bottom,
        };
    }
    if let Some(orientation) = contact.orientation {
        result.touchMask |= TOUCH_MASK_ORIENTATION;
        result.orientation = u32::from(orientation);
    }
    if let Some(pressure) = contact.pressure {
        result.touchMask |= TOUCH_MASK_PRESSURE;
        result.pressure = u32::from(pressure);
    }
    result
}

fn button_vk(button: MouseButton) -> i32 {
    i32::from(match button {
        MouseButton::Left => VK_LBUTTON,
        MouseButton::Right => VK_RBUTTON,
        MouseButton::Middle => VK_MBUTTON,
    })
}

fn button_input(button: MouseButton, down: bool) -> INPUT {
    let flags = match (button, down) {
        (MouseButton::Left, true) => MOUSEEVENTF_LEFTDOWN,
        (MouseButton::Left, false) => MOUSEEVENTF_LEFTUP,
        (MouseButton::Right, true) => MOUSEEVENTF_RIGHTDOWN,
        (MouseButton::Right, false) => MOUSEEVENTF_RIGHTUP,
        (MouseButton::Middle, true) => MOUSEEVENTF_MIDDLEDOWN,
        (MouseButton::Middle, false) => MOUSEEVENTF_MIDDLEUP,
    };
    mouse_input(0, 0, 0, flags)
}

fn mouse_input(x: i32, y: i32, data: u32, flags: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: x,
                dy: y,
                mouseData: data,
                dwFlags: flags,
                ..Default::default()
            },
        },
    }
}

fn key_input(key: Key, down: bool) -> INPUT {
    let (scan, flags) = match key {
        Key::Scan { code, extended } => (
            u16::from(code),
            KEYEVENTF_SCANCODE | if extended { KEYEVENTF_EXTENDEDKEY } else { 0 },
        ),
        Key::Unicode { unit } => (unit, KEYEVENTF_UNICODE),
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wScan: scan,
                dwFlags: flags | if down { 0 } else { KEYEVENTF_KEYUP },
                ..Default::default()
            },
        },
    }
}

fn send(input: INPUT) -> Result<()> {
    unsafe { SetLastError(0) };
    if unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) } == 1 {
        return Ok(());
    }
    let error = io::Error::last_os_error();
    ensure!(
        error.raw_os_error() != Some(0),
        "Windows did not accept the input. Check the target's integrity level."
    );
    Err(error).context("SendInput rejected the input")
}
