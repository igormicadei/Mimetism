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
EM_GETSEL = 0xB0
EM_SETSEL = 0xB1
EM_REPLACESEL = 0xC2
WM_CLOSE = 0x10
WM_KEYDOWN = 0x100
WM_CHAR = 0x102
WM_LBUTTONDOWN = 0x201
WM_LBUTTONUP = 0x202
WM_LBUTTONDBLCLK = 0x203
BM_CLICK = 0x00F5
LB_GETSEL = 0x187
LB_GETTEXT = 0x189
LB_GETCOUNT = 0x18B
LB_SETTOPINDEX = 0x197
LB_GETITEMRECT = 0x198
CB_GETCURSEL = 0x147
CB_SETCURSEL = 0x14E
CBN_SELCHANGE = 1
COLLECTION = 100
SETUP = 101
TASKS = 102
DISPLAYS = 103
START = 104
NAV_TRAIN = 112
TRAIN_MODEL = 113
VALIDATE_MODEL = 114
NAV_INFERENCE = 116
EXPORT_PLANS = 117
MOUSE = 121
TYPING = 122
PROFILE_DEVICE = 125
FINE_TUNE = 126
IMPORT_PROFILE = 127
EXPORT_PROFILE = 128
APP_LANGUAGE = 129
EDIT = 201
SUBMIT = 202


def wait_for(predicate, description, timeout=12):
    deadline = time.monotonic() + timeout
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


def click_button(hwnd, control):
    child = USER.GetDlgItem(hwnd, control)
    assert child and USER.IsWindowVisible(child) and USER.IsWindowEnabled(child), control
    assert USER.PostMessageW(child, BM_CLICK, 0, 0)


def select_combo(hwnd, control, index):
    child = USER.GetDlgItem(hwnd, control)
    assert USER.IsWindowEnabled(child), control
    assert USER.SendMessageW(child, CB_SETCURSEL, index, 0) == index
    USER.SendMessageW(hwnd, WM_COMMAND, control | CBN_SELCHANGE << 16, child)


def list_rows(hwnd):
    for index in range(USER.SendMessageW(hwnd, LB_GETCOUNT, 0, 0)):
        text = c.create_unicode_buffer(256)
        assert USER.SendMessageW(hwnd, LB_GETTEXT, index, c.addressof(text)) >= 0
        yield index, text.value, USER.SendMessageW(hwnd, LB_GETSEL, index, 0) > 0


def selected_rows(hwnd):
    return {label for _, label, selected in list_rows(hwnd) if selected}


def click_row(hwnd, index):
    assert USER.SendMessageW(hwnd, LB_SETTOPINDEX, index, 0) >= 0
    rect = win.RECT()
    assert USER.SendMessageW(hwnd, LB_GETITEMRECT, index, c.addressof(rect)) >= 0
    point = (rect.top + rect.bottom) // 2 << 16 | (rect.left + 12)
    assert USER.PostMessageW(hwnd, WM_LBUTTONDOWN, 1, point)
    assert USER.PostMessageW(hwnd, WM_LBUTTONUP, 0, point)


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


def check_collection_exercises(executable, root):
    from mimetism import Mimetism
    from sdk_python import OPTIONS, make_trials

    data = root / "exercise-collections"
    client = Mimetism(data_dir=data, executable=executable)
    ident = client.create_collection("Mouse collection", OPTIONS)["collection_id"]
    collection = data / ident
    make_trials(collection, ident)
    manifest = collection / "collection.json"
    mouse_trials = {path: path.read_bytes() for path in collection.glob("sessions/*/*.jsonl")}

    def launch():
        process = client.launch_app()
        try:
            main = wait_for(lambda: window(process.pid, lambda name: name == "Mimetism"), "the dashboard")
        except AssertionError:
            process.terminate()
            process.wait(timeout=5)
            raise
        return process, main

    def close(process, main):
        if process.poll() is None:
            USER.PostMessageW(main, WM_CLOSE, 0, 0)
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.terminate()
                process.wait(timeout=5)

    process, main = launch()
    try:
        tasks = USER.GetDlgItem(main, TASKS)
        displays = USER.GetDlgItem(main, DISPLAYS)
        assert USER.IsWindowEnabled(tasks) and USER.IsWindowEnabled(displays)
        assert selected_rows(tasks) == {"Point and click"}
        click_row(displays, 0)
        wait_for(lambda: USER.SendMessageW(displays, LB_GETSEL, 0, 0) == 0, "deselecting a saved display")
        click_row(displays, 0)
        wait_for(lambda: USER.SendMessageW(displays, LB_GETSEL, 0, 0) > 0, "reselecting the display")

        click_button(main, MOUSE)
        wait_for(lambda: len(selected_rows(tasks)) == 7, "the Mouse preset")
        click_button(main, TYPING)
        typing = {"Copy English", "Copy Brazilian Portuguese", "Copy French", "Correct a sentence"}
        wait_for(lambda: selected_rows(tasks) == typing, "the Typing preset")

        for index, label, checked in list(list_rows(tasks)):
            if checked and label != "Copy French":
                click_row(tasks, index)
                wait_for(lambda: USER.SendMessageW(tasks, LB_GETSEL, index, 0) == 0, f"deselecting {label}")
        assert selected_rows(tasks) == {"Copy French"}
        assert json.loads(manifest.read_text(encoding="utf-8"))["options"]["tasks"] == ["point"]

        select_combo(main, SETUP, 2)
        select_combo(main, APP_LANGUAGE, 1)
        assert control_text(USER.GetDlgItem(main, TYPING)) == "Digitar"
        assert control_text(USER.GetDlgItem(main, START)) == "Retomar coleta"
        assert selected_rows(tasks) == {"Copiar em francês"}
        assert USER.SendMessageW(USER.GetDlgItem(main, SETUP), CB_GETCURSEL, 0, 0) == 2

        click_button(main, START)
        arena = wait_for(
            lambda: window(process.pid, lambda name: name == "Mimetism") if not USER.IsWindowVisible(main) else None,
            "the typing arena",
        )
        submit = wait_for(lambda: USER.GetDlgItem(arena, SUBMIT), "the typing editor")
        assert control_text(submit) == "Enviar"
        assert USER.PostMessageW(arena, WM_KEYDOWN, 0x1B, 0)
        wait_for(lambda: USER.IsWindowVisible(main), "the dashboard after pausing")

        updated = json.loads(manifest.read_text(encoding="utf-8"))
        assert updated["collection_id"] == ident
        assert updated["options"]["tasks"] == ["copy_french"]
        assert updated["options"]["setup"] == "both"
        new_trials = set(collection.glob("sessions/*/*.jsonl")) - mouse_trials.keys()
        assert new_trials, "The keyboard run should save a trial to the original collection"
        for path in new_trials:
            trial = json.loads(path.read_text(encoding="utf-8").splitlines()[0])["data"]["trial"]
            assert trial["condition"]["task"] == "copy_french"
            assert trial["prompt"].startswith(("Le ", "Nous ", "La ", "Où ", "L'", "Après ", "Il ", "Ma ", "Pourriez-", "Écris ", "Les "))
        assert all(path.read_bytes() == original for path, original in mouse_trials.items())
    finally:
        close(process, main)

    process, main = launch()
    try:
        assert USER.SendMessageW(USER.GetDlgItem(main, APP_LANGUAGE), CB_GETCURSEL, 0, 0) == 1
        assert selected_rows(USER.GetDlgItem(main, TASKS)) == {"Copiar em francês"}
        select_combo(main, APP_LANGUAGE, 0)
        assert control_text(USER.GetDlgItem(main, TYPING)) == "Typing"
        assert selected_rows(USER.GetDlgItem(main, TASKS)) == {"Copy French"}
    finally:
        close(process, main)
    print("Saved collections accept new exercise selections and keep previous rounds. Both app languages passed.")


def check_sentence_correction(executable, root):
    from mimetism import Mimetism
    from sdk_python import OPTIONS, write_json

    data = root / "correction-collections"
    client = Mimetism(data_dir=data, executable=executable)
    options = {**OPTIONS, "setup": "both", "tasks": ["copy_portuguese", "edit"]}
    ident = client.create_collection("Brazilian Portuguese exercises", options)["collection_id"]
    collection = data / ident
    layout = client.layout()
    for _ in range(8):
        add_timing_trials(collection, ident, layout, write_json, copy_task="copy_portuguese")
    old_trials = set(collection.glob("sessions/*/*.jsonl"))
    corrections = {
        "onibus": "ônibus",
        "quejo": "queijo",
        "qaurta-feira": "quarta-feira",
        "cosinha": "cozinha",
    }
    process = client.launch_app()
    main = None
    try:
        main = wait_for(lambda: window(process.pid, lambda title: title == "Mimetism"), "the dashboard")
        assert control_text(USER.GetDlgItem(main, APP_LANGUAGE)) == "English"
        click_button(main, START)
        arena = wait_for(
            lambda: window(process.pid, lambda title: title == "Mimetism") if not USER.IsWindowVisible(main) else None,
            "the correction arena",
        )
        edit = wait_for(lambda: USER.GetDlgItem(arena, EDIT), "the correction editor")
        original = control_text(edit)
        wrong = next(word for word in corrections if word in original)
        assert not USER.GetDlgItem(arena, SUBMIT), "Correction should submit from the keyboard"
        assert USER.SendMessageW(edit, EM_GETSEL, 0, 0) == 0
        point = 12 << 16 | 160
        for message, buttons in [(WM_LBUTTONDOWN, 1), (WM_LBUTTONUP, 0),
                                 (WM_LBUTTONDBLCLK, 1), (WM_LBUTTONUP, 0)]:
            USER.SendMessageW(edit, message, buttons, point)
        assert USER.SendMessageW(edit, EM_GETSEL, 0, 0) == 0, "Clicks should leave the caret and selection alone"
        assert USER.PostMessageW(edit, WM_KEYDOWN, 0x27, 1)
        wait_for(lambda: USER.SendMessageW(edit, EM_GETSEL, 0, 0) == 0x00010001, "arrow-key navigation")

        expected = original.replace(wrong, corrections[wrong])
        USER.SendMessageW(edit, EM_SETSEL, 0, -1)
        for character in expected:
            assert USER.PostMessageW(edit, WM_CHAR, ord(character), 1)
        wait_for(lambda: control_text(edit) == expected, "the corrected text")
        assert USER.PostMessageW(edit, WM_KEYDOWN, 0x0D, 1)
        new_trials = wait_for(lambda: set(collection.glob("sessions/*/*.jsonl")) - old_trials, "the saved correction")
        result = json.loads(next(iter(new_trials)).read_text(encoding="utf-8").splitlines()[0])["data"]
        assert result["status"] == "recognized"
        assert result["trial"]["condition"]["task"] == "edit"
        assert result["trial"]["prompt"] == expected
    finally:
        if process.poll() is None:
            if main:
                USER.PostMessageW(main, WM_CLOSE, 0, 0)
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.terminate()
                process.wait(timeout=5)
    print("Portuguese sentence correction follows the exercise selection and accepts keyboard editing.")


def exercise(executable, root, screenshot=None, mouse_screenshot=None, narrow_screenshot=None):
    sys.path.insert(0, str(ROOT / "packages/python/src"))
    from mimetism import Mimetism
    from sdk_python import LAYOUT, OPTIONS, make_trials, write_json

    data = root / "collections"
    client = Mimetism(data_dir=data, executable=executable)
    options = {**OPTIONS, "tasks": ["point", "copy_english", "copy_portuguese", "copy_french", "tap"]}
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
        button(main, NAV_INFERENCE)
        validate = wait_for(
            lambda: USER.GetDlgItem(main, VALIDATE_MODEL) if USER.IsWindowVisible(USER.GetDlgItem(main, VALIDATE_MODEL)) else None,
            "the keyboard inference screen",
        )
        assert USER.IsWindowVisible(selector) and USER.IsWindowEnabled(validate)
        click_button(main, VALIDATE_MODEL)
        wait_for(lambda: control_text(validate) == "Stop tests", "the active keyboard preview")
        click_button(main, VALIDATE_MODEL)
        wait_for(lambda: control_text(validate) == "Run 5 tests", "the stopped keyboard preview")
        click_button(main, VALIDATE_MODEL)
        report_path = collection / "keyboard-validation.json"
        wait_for(report_path.is_file, "the keyboard inference results", timeout=90)
        report = json.loads(report_path.read_text(encoding="utf-8"))
        assert report["trained_unix_ms"] == json.loads(profile.read_text(encoding="utf-8"))["trained_unix_ms"]
        assert len(report["rounds"]) == 5
        assert {row["task"] for row in report["rounds"]} == {"copy_english", "copy_portuguese", "copy_french"}
        assert all(row["prompt"] == row["typed"] for row in report["rounds"])
        assert all(row["plan"]["generator"]["device"] == "keyboard" for row in report["rounds"])
        click_button(main, EXPORT_PLANS)
        plans = root / "keyboard-plans.json"
        file_dialog(process.pid, plans)
        wait_for(plans.is_file, "the exported keyboard test plans")
        assert len(json.loads(plans.read_text(encoding="utf-8"))["plans"]) == 5
        button(main, NAV_TRAIN)
        wait_for(lambda: USER.IsWindowVisible(USER.GetDlgItem(main, TRAIN_MODEL)), "the training screen")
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
    print("Windows dashboard training, profile transfer, fine-tuning, and keyboard inference passed.")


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
        root = Path(temp)
        exercise(executable, root, options.screenshot, options.mouse_screenshot, options.narrow_screenshot)
        check_collection_exercises(executable, root)
        check_sentence_correction(executable, root)


if __name__ == "__main__":
    main()
