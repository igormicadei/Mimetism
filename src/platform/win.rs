use crate::model::{Digitizer, Display, Layout, Point, Rect};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Devices::Display::*,
    Foundation::*,
    Graphics::Gdi::*,
    System::{
        LibraryLoader::{GetModuleHandleW, GetProcAddress},
        Performance::*,
    },
    UI::{
        Controls::{POINTER_DEVICE_INFO, POINTER_DEVICE_TYPE_TOUCH},
        HiDpi::*,
        Input::{KeyboardAndMouse::*, Pointer::*, *},
        WindowsAndMessaging::*,
    },
};

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
pub fn from_wide(text: &[u16]) -> String {
    String::from_utf16_lossy(&text[..text.iter().position(|&c| c == 0).unwrap_or(text.len())])
}
pub fn rect(r: RECT) -> Rect {
    Rect {
        left: r.left,
        top: r.top,
        right: r.right,
        bottom: r.bottom,
    }
}
pub fn point(p: POINT) -> Point {
    Point { x: p.x, y: p.y }
}
pub fn cursor() -> Point {
    let mut result = POINT::default();
    unsafe {
        GetCursorPos(&mut result);
    }
    point(result)
}
pub fn client_point(window: HWND, position: Point) -> Point {
    let mut result = POINT {
        x: position.x,
        y: position.y,
    };
    unsafe {
        ClientToScreen(window, &mut result);
    }
    point(result)
}
pub fn message_point(window: HWND, lparam: LPARAM) -> Point {
    client_point(
        window,
        Point {
            x: (lparam as i16).into(),
            y: ((lparam >> 16) as i16).into(),
        },
    )
}
pub fn instance() -> HINSTANCE {
    unsafe { GetModuleHandleW(null()) }
}
pub fn text(window: HWND) -> String {
    unsafe {
        let size = GetWindowTextLengthW(window).max(0);
        let mut result = vec![0; size as usize + 1];
        GetWindowTextW(window, result.as_mut_ptr(), size + 1);
        from_wide(&result)
    }
}
pub fn set_text(window: HWND, value: &str) {
    unsafe {
        SetWindowTextW(window, wide(value).as_ptr());
    }
}
pub fn send(window: HWND, message: u32, param: usize, value: isize) -> isize {
    unsafe { SendMessageW(window, message, param, value) }
}

#[derive(Clone, Copy)]
pub struct Clock {
    pub origin: i64,
    pub frequency: i64,
}

impl Clock {
    pub fn new() -> Result<Self> {
        let mut frequency = 0;
        ensure!(
            unsafe { QueryPerformanceFrequency(&mut frequency) } != 0 && frequency > 0,
            "Windows high-resolution clock is unavailable"
        );
        Ok(Self {
            origin: counter(),
            frequency,
        })
    }
    pub fn stamp(self, counter: i64) -> u64 {
        (((counter - self.origin).max(0) as i128 * 1_000_000) / self.frequency as i128) as u64
    }
    pub fn now(self) -> u64 {
        self.stamp(counter())
    }
}

pub fn counter() -> i64 {
    let mut counter = 0;
    unsafe {
        QueryPerformanceCounter(&mut counter);
    }
    counter
}

pub struct NativeLayout {
    pub layout: Layout,
    pub touch_devices: HashMap<usize, usize>,
}

pub fn enumerate() -> Result<NativeLayout> {
    let mut entries: Vec<(HMONITOR, MONITORINFOEXW)> = Vec::new();
    ensure!(
        unsafe {
            EnumDisplayMonitors(
                null_mut(),
                null(),
                Some(monitor),
                &mut entries as *mut _ as LPARAM,
            )
        } != 0,
        "Could not enumerate displays"
    );
    entries.sort_by_key(|(_, info)| {
        (
            info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY == 0,
            info.monitorInfo.rcMonitor.left,
            info.monitorInfo.rcMonitor.top,
        )
    });
    let mut displays = Vec::new();
    let mut touch_devices = HashMap::new();
    let (outputs, names) = display_paths();
    let digitizers = touch_devices_info();
    for (handle, info) in entries {
        let bounds = rect(info.monitorInfo.rcMonitor);
        if bounds.width() <= 0
            || bounds.height() <= 0
            || displays
                .iter()
                .any(|display: &Display| display.bounds == bounds)
        {
            continue;
        }
        let device = from_wide(&info.szDevice);
        let mut mode = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        let current = unsafe {
            EnumDisplaySettingsW(info.szDevice.as_ptr(), ENUM_CURRENT_SETTINGS, &mut mode)
        } != 0;
        let rotation_degrees = if current {
            match unsafe { mode.Anonymous1.Anonymous2.dmDisplayOrientation } {
                DMDO_90 => 90,
                DMDO_180 => 180,
                DMDO_270 => 270,
                _ => 0,
            }
        } else {
            0
        };
        let mut mapped = Vec::new();
        for digitizer in digitizers
            .iter()
            .filter(|digitizer| digitizer.monitor == handle)
        {
            let mut sensor = RECT::default();
            let mut screen = RECT::default();
            if unsafe { GetPointerDeviceRects(digitizer.device, &mut sensor, &mut screen) } == 0 {
                continue;
            }
            let index = touch_devices.len();
            touch_devices.insert(digitizer.device as usize, index);
            mapped.push(Digitizer {
                index,
                sensor_himetric: rect(sensor),
                screen: rect(screen),
                contacts: digitizer.maxActiveContacts,
            });
        }
        displays.push(Display {
            name: names
                .get(&device)
                .cloned()
                .unwrap_or_else(|| format!("Display {}", displays.len() + 1)),
            device,
            bounds,
            primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            dpi: dpi_at(bounds),
            rotation_degrees,
            refresh_hz: if current { mode.dmDisplayFrequency } else { 0 },
            digitizers: mapped,
        });
    }
    ensure!(!displays.is_empty(), "No active display was found");
    Ok(NativeLayout {
        layout: Layout {
            outputs: outputs.max(displays.len()),
            displays,
        },
        touch_devices,
    })
}

unsafe extern "system" fn monitor(h: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
    let mut info: MONITORINFOEXW = unsafe { zeroed() };
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if unsafe { GetMonitorInfoW(h, &mut info.monitorInfo) } != 0 {
        unsafe { &mut *(data as *mut Vec<(HMONITOR, MONITORINFOEXW)>) }.push((h, info));
    }
    1
}

fn dpi_at(bounds: Rect) -> u32 {
    let center = bounds.center();
    unsafe {
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            wide("STATIC").as_ptr(),
            null(),
            WS_POPUP,
            center.x,
            center.y,
            1,
            1,
            null_mut(),
            null_mut(),
            instance(),
            null(),
        );
        if window.is_null() {
            return 96;
        }
        let dpi = GetDpiForWindow(window).max(96);
        DestroyWindow(window);
        dpi
    }
}

fn display_paths() -> (usize, HashMap<String, String>) {
    unsafe {
        let mut path_count = 0;
        let mut mode_count = 0;
        for _ in 0..3 {
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count)
                != 0
            {
                break;
            }
            let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
            let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
            let result = QueryDisplayConfig(
                QDC_ONLY_ACTIVE_PATHS,
                &mut path_count,
                paths.as_mut_ptr(),
                &mut mode_count,
                modes.as_mut_ptr(),
                null_mut(),
            );
            if result == ERROR_INSUFFICIENT_BUFFER {
                continue;
            }
            if result != 0 {
                break;
            }
            let mut names = HashMap::new();
            for path in paths.iter().take(path_count as usize) {
                let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                    header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                        r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                        size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                        adapterId: path.sourceInfo.adapterId,
                        id: path.sourceInfo.id,
                    },
                    ..Default::default()
                };
                let mut target = DISPLAYCONFIG_TARGET_DEVICE_NAME {
                    header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
                        r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                        size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32,
                        adapterId: path.targetInfo.adapterId,
                        id: path.targetInfo.id,
                    },
                    ..Default::default()
                };
                if DisplayConfigGetDeviceInfo(&mut source.header) == 0
                    && DisplayConfigGetDeviceInfo(&mut target.header) == 0
                {
                    let key = from_wide(&source.viewGdiDeviceName);
                    let name = from_wide(&target.monitorFriendlyDeviceName);
                    if !name.is_empty() {
                        names.entry(key).or_insert(name);
                    }
                }
            }
            return (path_count as usize, names);
        }
    }
    (0, HashMap::new())
}

fn touch_devices_info() -> Vec<POINTER_DEVICE_INFO> {
    unsafe {
        let mut count = 0;
        if GetPointerDevices(&mut count, null_mut()) == 0 || count == 0 {
            return Vec::new();
        }
        let mut devices = vec![POINTER_DEVICE_INFO::default(); count as usize];
        if GetPointerDevices(&mut count, devices.as_mut_ptr()) == 0 {
            return Vec::new();
        }
        devices.truncate(count as usize);
        devices.retain(|device| device.pointerDeviceType == POINTER_DEVICE_TYPE_TOUCH);
        devices.sort_by_key(|device| (device.maxActiveContacts, from_wide(&device.productString)));
        devices
    }
}

pub fn register_raw(window: HWND) -> Result<()> {
    let devices = [
        RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 2,
            dwFlags: 0,
            hwndTarget: window,
        },
        RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 6,
            dwFlags: 0,
            hwndTarget: window,
        },
    ];
    if unsafe {
        RegisterRawInputDevices(
            devices.as_ptr(),
            devices.len() as u32,
            size_of::<RAWINPUTDEVICE>() as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error().into());
    }
    Ok(())
}

pub fn raw(lparam: LPARAM) -> Option<RAWINPUT> {
    let mut packet = RAWINPUT::default();
    let mut len = size_of::<RAWINPUT>() as u32;
    let read = unsafe {
        GetRawInputData(
            lparam as HRAWINPUT,
            RID_INPUT,
            (&mut packet as *mut RAWINPUT).cast(),
            &mut len,
            size_of::<RAWINPUTHEADER>() as u32,
        )
    };
    (read != u32::MAX && read >= size_of::<RAWINPUTHEADER>() as u32).then_some(packet)
}

pub fn input_source() -> INPUT_MESSAGE_SOURCE {
    let mut source = INPUT_MESSAGE_SOURCE::default();
    unsafe {
        GetCurrentInputMessageSource(&mut source);
    }
    source
}

pub fn promoted_touch() -> bool {
    let extra = unsafe { GetMessageExtraInfo() } as u32;
    input_source().deviceType == IMDT_TOUCH
        || (extra & 0xffff_ff00 == 0xff51_5700 && extra & 0x80 != 0)
}

pub fn keyboard_layout() -> String {
    let mut layout = [0; 9];
    unsafe {
        GetKeyboardLayoutNameW(layout.as_mut_ptr());
    }
    from_wide(&layout)
}

pub fn modifiers() -> Value {
    let pressed = |key: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(key)) } < 0;
    json!({ "shift": pressed(VK_SHIFT), "control": pressed(VK_CONTROL), "alt": pressed(VK_MENU),
        "alt_right": pressed(VK_RMENU), "caps_lock": unsafe { GetKeyState(i32::from(VK_CAPITAL)) } & 1 == 1 })
}

pub fn settings() -> Value {
    let mut acceleration = [0i32; 3];
    let mut speed = 0i32;
    let mut wheel = 0u32;
    let mut horizontal = 0u32;
    let mut version = [0u32; 3];
    let mut mouse_buttons_swapped = false;
    unsafe {
        // RtlGetVersion's OSVERSIONINFOW layout starts with size and three version fields.
        let mut system = [0u32; 69];
        system[0] = size_of::<[u32; 69]>() as u32;
        let module = GetModuleHandleW(wide("ntdll.dll").as_ptr());
        if let Some(function) = GetProcAddress(module, c"RtlGetVersion".as_ptr().cast()) {
            let get_version: unsafe extern "system" fn(*mut u32) -> i32 =
                std::mem::transmute(function);
            if get_version(system.as_mut_ptr()) == 0 {
                version.copy_from_slice(&system[1..4]);
            }
        }
        let _ = SystemParametersInfoW(SPI_GETMOUSE, 0, acceleration.as_mut_ptr().cast(), 0);
        let _ = SystemParametersInfoW(SPI_GETMOUSESPEED, 0, (&mut speed as *mut i32).cast(), 0);
        let _ = SystemParametersInfoW(
            SPI_GETWHEELSCROLLLINES,
            0,
            (&mut wheel as *mut u32).cast(),
            0,
        );
        let _ = SystemParametersInfoW(
            SPI_GETWHEELSCROLLCHARS,
            0,
            (&mut horizontal as *mut u32).cast(),
            0,
        );
        mouse_buttons_swapped |= GetSystemMetrics(SM_SWAPBUTTON) != 0;
    }
    json!({ "os": "windows", "os_version": version, "architecture": std::env::consts::ARCH,
        "keyboard_layout": keyboard_layout(), "mouse_speed": speed, "mouse_acceleration": acceleration,
        "double_click_ms": unsafe { GetDoubleClickTime() }, "mouse_buttons_swapped": mouse_buttons_swapped,
        "wheel_lines": wheel, "wheel_chars": horizontal, "capture": "foreground_only" })
}

pub fn touch_frames(id: u32, message: u32) -> Option<(Vec<POINTER_TOUCH_INFO>, bool)> {
    unsafe {
        let mut kind = 0;
        if GetPointerType(id, &mut kind) == 0 || kind != PT_TOUCH {
            return None;
        }
        let mut pointers = 0;
        if message == WM_POINTERUPDATE {
            let mut entries = 0;
            if GetPointerFrameTouchInfoHistory(id, &mut entries, &mut pointers, null_mut()) != 0 {
                let capacity = (entries as usize).saturating_mul(pointers as usize);
                if capacity > 0 && capacity <= 16_384 {
                    let mut frames = vec![POINTER_TOUCH_INFO::default(); capacity];
                    let width = pointers as usize;
                    if GetPointerFrameTouchInfoHistory(
                        id,
                        &mut entries,
                        &mut pointers,
                        frames.as_mut_ptr(),
                    ) != 0
                    {
                        let truncated = entries as usize * pointers as usize > capacity
                            || width != pointers as usize;
                        frames.truncate(capacity.min(entries as usize * pointers as usize));
                        return Some((
                            frames
                                .chunks(pointers.max(1) as usize)
                                .rev()
                                .flatten()
                                .copied()
                                .collect(),
                            truncated,
                        ));
                    }
                }
            }
        } else if GetPointerFrameTouchInfo(id, &mut pointers, null_mut()) != 0
            && (1..=256).contains(&pointers)
        {
            let mut frame = vec![POINTER_TOUCH_INFO::default(); pointers as usize];
            if GetPointerFrameTouchInfo(id, &mut pointers, frame.as_mut_ptr()) != 0 {
                frame.truncate(pointers as usize);
                return Some((frame, false));
            }
        }
        let mut contact = POINTER_TOUCH_INFO::default();
        if GetPointerTouchInfo(id, &mut contact) != 0 {
            return Some((
                vec![contact],
                message == WM_POINTERUPDATE && contact.pointerInfo.historyCount > 1,
            ));
        }
        Some((Vec::new(), true))
    }
}
