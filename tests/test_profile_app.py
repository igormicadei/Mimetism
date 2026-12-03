"""Exercise the Windows profile dashboard with a disposable collection."""

import argparse
import ctypes as c
import ctypes.wintypes as win
import json
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from test_profiles import ROOT, add_timing_trials

USER = c.WinDLL("user32", use_last_error=True)
USER.SetThreadDpiAwarenessContext.argtypes = [c.c_void_p]
USER.SetThreadDpiAwarenessContext.restype = c.c_void_p
USER.GetDlgItem.argtypes = [win.HWND, c.c_int]
USER.GetDlgItem.restype = win.HWND
USER.GetParent.argtypes = [win.HWND]
USER.GetParent.restype = win.HWND
USER.GetDlgCtrlID.argtypes = [win.HWND]
USER.GetWindowRect.argtypes = [win.HWND, c.POINTER(win.RECT)]
USER.SetWindowPos.argtypes = [win.HWND, win.HWND, c.c_int, c.c_int, c.c_int, c.c_int, win.UINT]
USER.GetDpiForWindow.argtypes = [win.HWND]
USER.GetDpiForWindow.restype = win.UINT
USER.GetClassNameW.argtypes = [win.HWND, win.LPWSTR, c.c_int]
USER.SendMessageW.argtypes = [win.HWND, win.UINT, win.WPARAM, win.LPARAM]
USER.SendMessageW.restype = win.LPARAM
USER.PostMessageW.argtypes = [win.HWND, win.UINT, win.WPARAM, win.LPARAM]
USER.IsWindowEnabled.argtypes = [win.HWND]
USER.IsWindowVisible.argtypes = [win.HWND]
CALLBACK = c.WINFUNCTYPE(win.BOOL, win.HWND, win.LPARAM)

WM_COMMAND = 0x111
WM_NEXTDLGCTL = 0x28
EM_SETSEL = 0xB1
EM_REPLACESEL = 0xC2
WM_CLOSE = 0x10
CB_SETCURSEL = 0x14E
CBN_SELCHANGE = 1
COLLECTION = 100
NAV_TRAIN = 112
TRAIN_MODEL = 113
PROFILE_DEVICE = 125
FINE_TUNE = 126
IMPORT_PROFILE = 127
EXPORT_PROFILE = 128


def wait_for(predicate, description):
    deadline = time.monotonic() + 12
    while time.monotonic() < deadline:
        value = predicate()
        if value:
            return value
        time.sleep(0.05)
    raise AssertionError(f"Timed out waiting for {description}")


def window(pid, title):
    matches = []

    @CALLBACK
    def visit(hwnd, _):
        owner = win.DWORD()
        USER.GetWindowThreadProcessId(hwnd, c.byref(owner))
        if owner.value == pid and USER.IsWindowVisible(hwnd):
            text = c.create_unicode_buffer(256)
            USER.GetWindowTextW(hwnd, text, len(text))
            if title(text.value):
                matches.append(hwnd)
        return True

    USER.EnumWindows(visit, 0)
    return next(iter(matches), None)


def command(hwnd, control, detail=0):
    assert USER.PostMessageW(hwnd, WM_COMMAND, control | detail << 16, 0)


def button(hwnd, control):
    handle = USER.GetDlgItem(hwnd, control)
    assert handle and USER.IsWindowVisible(handle) and USER.IsWindowEnabled(handle), control
    command(hwnd, control)


def profile_count(path):
    if not path.is_file():
        return 0
    data = json.loads(path.read_text(encoding="utf-8"))
    return len(data["trial_ids"])


def class_name(hwnd):
    value = c.create_unicode_buffer(64)
    USER.GetClassNameW(hwnd, value, len(value))
    return value.value


def control_text(hwnd):
    text = c.create_unicode_buffer(2048)
    USER.SendMessageW(hwnd, 0x0D, len(text), c.addressof(text))
    return text.value


def control_ids(hwnd, modal):
    while hwnd and hwnd != modal:
        yield USER.GetDlgCtrlID(hwnd)
        hwnd = USER.GetParent(hwnd)


def file_dialog(pid, path):
    modal = wait_for(lambda: window(pid, lambda title: title != "Mimetism"), "the profile file chooser")
    edits = []

    @CALLBACK
    def visit(hwnd, _):
        if class_name(hwnd) == "Edit":
            edits.append((hwnd, list(control_ids(hwnd, modal)), control_text(hwnd)))
        return True

    USER.EnumChildWindows(win.HWND(modal), visit, 0)
    edit = next((hwnd for hwnd, ids, _ in edits if 1001 in ids or 0x47C in ids or 0x480 in ids), None)
    assert edit, f"File chooser has no filename edit field: {edits}"
    text = c.create_unicode_buffer(str(path))
    USER.SendMessageW(modal, WM_NEXTDLGCTL, edit, 1)
    USER.SendMessageW(edit, EM_SETSEL, 0, -1)
    USER.SendMessageW(edit, EM_REPLACESEL, 1, c.addressof(text))
    assert control_text(edit) == str(path)
    ok_button = USER.GetDlgItem(modal, 1)
    assert ok_button, "File chooser has no confirmation button"
    assert USER.PostMessageW(ok_button, 0x00F5, 0, 0)  # BM_CLICK
    wait_for(lambda: not USER.IsWindowVisible(modal), "the file chooser to close")


def rectangle(hwnd):
    r = win.RECT()
    assert USER.GetWindowRect(hwnd, c.byref(r))
    return r


def check_layout(hwnd, narrow_screenshot=None):
    # Resize in physical pixels, even when the test launches from a DPI-unaware shell.
    assert USER.SetThreadDpiAwarenessContext(-4)
    controls = [PROFILE_DEVICE, TRAIN_MODEL, FINE_TUNE, IMPORT_PROFILE, EXPORT_PROFILE]
    original = rectangle(hwnd)
    dpi = USER.GetDpiForWindow(hwnd)
    for width, height in ((original.right - original.left, original.bottom - original.top),
                          (700 * dpi // 96, 560 * dpi // 96)):
        assert USER.SetWindowPos(hwnd, None, 0, 0, width, height, 0x16)
        time.sleep(0.15)
        bounds = rectangle(hwnd)
        layout = [rectangle(USER.GetDlgItem(hwnd, control)) for control in controls]
        for i, current in enumerate(layout):
            assert bounds.left <= current.left < current.right <= bounds.right, i
            assert bounds.top <= current.top < current.bottom <= bounds.bottom, i
            for prior in layout[:i]:
                assert (current.bottom <= prior.top or prior.bottom <= current.top
                        or current.left >= prior.right or prior.left >= current.right), i
    assert layout[1].top < layout[3].top, "The narrow layout should stack the action rows"
    if narrow_screenshot is not None:
        capture(hwnd, narrow_screenshot)
    assert USER.SetWindowPos(hwnd, None, 0, 0, original.right - original.left, original.bottom - original.top, 0x16)
    time.sleep(0.15)


def capture(hwnd, destination):
    from PIL import ImageGrab

    time.sleep(0.2)
    image = ImageGrab.grab(window=hwnd).convert("RGB")
    image.thumbnail((1440, 900))
    image.save(destination, optimize=True)


def exercise(executable, root, screenshot=None, mouse_screenshot=None, narrow_screenshot=None):
    sys.path.insert(0, str(ROOT / "packages/python/src"))
    from mimetism import Mimetism
    from sdk_python import LAYOUT, OPTIONS, make_trials, write_json

    data = root / "collections"
    client = Mimetism(data_dir=data, executable=executable)
    options = {**OPTIONS, "tasks": ["point", "copy_english", "tap"]}
    ident = client.create_collection("Profile demonstration", options)["collection_id"]
    collection = data / ident
    make_trials(collection, ident)
    add_timing_trials(collection, ident, LAYOUT, write_json)
    process = client.launch_app()
    main = None
    try:
        main = wait_for(lambda: window(process.pid, lambda name: name == "Mimetism"), "the dashboard")
        button(main, NAV_TRAIN)
        selector = wait_for(
            lambda: USER.GetDlgItem(main, PROFILE_DEVICE)
            if USER.IsWindowVisible(USER.GetDlgItem(main, PROFILE_DEVICE)) else None,
            "the profile device picker",
        )

        def select(index):
            assert USER.SendMessageW(selector, CB_SETCURSEL, index, 0) == index
            command(main, PROFILE_DEVICE, CBN_SELCHANGE)
            time.sleep(0.1)

        select(1)
        button(main, TRAIN_MODEL)
        profile = collection / "keyboard-profile.json"
        wait_for(lambda: profile_count(profile) == 3, "a freshly trained keyboard profile")
        wait_for(lambda: USER.IsWindowEnabled(USER.GetDlgItem(main, EXPORT_PROFILE)), "Export profile")
        button(main, EXPORT_PROFILE)
        exported = root / "keyboard-transfer.json"
        file_dialog(process.pid, exported)
        wait_for(exported.is_file, "the exported keyboard profile")
        assert profile_count(exported) == 3

        before_import = profile.stat().st_mtime_ns
        button(main, IMPORT_PROFILE)
        file_dialog(process.pid, exported)
        replace = wait_for(
            lambda: window(process.pid, lambda caption: caption == "Replace profile"),
            "the profile replacement confirmation",
        )
        command(replace, 6)
        wait_for(lambda: profile.stat().st_mtime_ns > before_import, "the imported keyboard profile")

        add_timing_trials(collection, ident, LAYOUT, write_json)
        USER.SendMessageW(main, WM_COMMAND, COLLECTION | CBN_SELCHANGE << 16, 0)
        button(main, FINE_TUNE)
        wait_for(lambda: profile_count(profile) == 6, "the refined keyboard profile")
        wait_for(lambda: USER.IsWindowEnabled(selector), "the device picker after fine-tuning")
        check_layout(main, narrow_screenshot)
        if screenshot is not None:
            capture(main, screenshot)
        select(2)
        button(main, TRAIN_MODEL)
        wait_for(lambda: profile_count(collection / "touch-profile.json") == 6, "the touch profile")
        wait_for(lambda: USER.IsWindowEnabled(selector), "the device picker after touch training")
        select(0)
        button(main, TRAIN_MODEL)
        wait_for(lambda: (collection / "mouse-model.json").is_file(), "the mouse profile")
        wait_for(lambda: USER.IsWindowEnabled(selector), "the device picker after mouse training")
        if mouse_screenshot is not None:
            capture(main, mouse_screenshot)
    finally:
        if process.poll() is None:
            if main:
                USER.PostMessageW(main, WM_CLOSE, 0, 0)
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.terminate()
                process.wait(timeout=5)
    print("Windows dashboard device selection, training, import, export, and fine-tuning passed.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path)
    parser.add_argument("--screenshot", type=Path)
    parser.add_argument("--mouse-screenshot", type=Path)
    parser.add_argument("--narrow-screenshot", type=Path)
    options = parser.parse_args()
    if options.exe is None:
        subprocess.run(["cargo", "build", "--locked"], cwd=ROOT, check=True)
    executable = (options.exe or ROOT / "target/debug/mimetism.exe").resolve()
    with tempfile.TemporaryDirectory(prefix="mimetism-profile-app-") as temp:
        exercise(executable, Path(temp), options.screenshot, options.mouse_screenshot, options.narrow_screenshot)


if __name__ == "__main__":
    main()
