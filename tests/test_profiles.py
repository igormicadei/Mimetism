"""Verify fresh, imported, and fine-tuned profiles using synthetic capture sessions."""

import argparse
import json
import subprocess
import sys
import tempfile
from pathlib import Path
from uuid import uuid4

ROOT = Path(__file__).resolve().parents[1]


def add_timing_trials(folder, collection_id, layout, write_json, copy_task="copy_english"):
    session_id = str(uuid4())
    layout_key = f"timing-{session_id}"
    session = folder / "sessions" / session_id
    session.mkdir()
    write_json(session / "session.json", {
        "schema_version": 1, "collector_version": "profile smoke",
        "session_id": session_id, "collection_id": collection_id,
        "started_unix_ms": 3, "qpc_origin": 0, "qpc_frequency": 1_000_000,
        "layout_key": layout_key, "layout": layout, "settings": {},
    })
    point = {"x": 300, "y": 300}
    area = {"left": 290, "top": 290, "right": 310, "bottom": 310}

    def key(vk, down):
        return {"device": 1, "scan_code": vk, "virtual_key": vk, "down": down, "repeat": False}

    def touch(flags, at):
        return {"contacts": [{"id": 1, "flags": flags, "input_us": at}]}

    for task in (copy_task, "tap"):
        for i in range(3):
            trial_id = str(uuid4())
            cue = 100_000
            if task == copy_task:
                observations = [
                    (500_000, "raw_key", key(65, True)),
                    (640_000, "raw_key", key(65, False)),
                    (820_000, "raw_key", key(32, True)),
                    (960_000, "raw_key", key(32, False)),
                    (1_260_000, "raw_key", key(66, True)),
                    (1_400_000, "raw_key", key(66, False)),
                ]
            else:
                observations = [
                    (600_000, "touch_frame", touch(0x10000, 600_000)),
                    (620_000, "touch_frame", touch(0x20000, 620_000)),
                    (640_000, "touch_frame", touch(0x20000, 640_000)),
                    (800_000, "touch_frame", touch(0x40000, 800_000)),
                ]
            data = {
                "trial_id": trial_id, "session_id": session_id, "layout_key": layout_key,
                "started_us": 90_000, "finished_us": 1_500_000, "cue_us": cue,
                "status": "recognized", "practice": False, "outcome": "hit", "events_dropped": 0,
                "trial": {
                    "seed": i, "condition": {"task": task, "from": 0, "to": 0},
                    "start": point, "target": area, "requested_end": point, "target_dip": 20,
                    "start_zone": 0, "target_zone": 4, "size_class": 0, "variant": 0,
                    "lead_us": 100_000, "hold_us": 0, "follow_us": 0,
                    "prompt": "private fixture sentence", "initial_text": "",
                    "requested_scale": 1, "requested_rotation": 0,
                },
            }
            rows = [{"record": "trial", "data": data}]
            for seq, (at, kind, event) in enumerate(observations):
                rows.append({
                    "record": "event", "trial_id": trial_id,
                    "data": {"t_us": at, "seq": seq, "kind": kind, "data": event},
                })
            (session / f"{trial_id}.jsonl").write_text(
                "".join(json.dumps(row) + "\n" for row in rows), encoding="utf-8"
            )


def exercise(exe, directory):
    sys.path.insert(0, str(ROOT / "packages/python/src"))
    from mimetism import Mimetism, MimetismError
    from sdk_python import LAYOUT, OPTIONS, START, TARGET, make_trials, write_json

    root = directory / "collections"
    client = Mimetism(data_dir=root, executable=exe)
    options = {**OPTIONS, "tasks": ["point", "copy_english", "tap"]}
    a = client.create_collection("Fresh dataset", options)["collection_id"]
    b = client.create_collection("Refinement dataset", options)["collection_id"]
    for collection_id in (a, b):
        make_trials(root / collection_id, collection_id)
        add_timing_trials(root / collection_id, collection_id, LAYOUT, write_json)

    for device, sample_count in (("mouse", 6), ("keyboard", 3), ("touch", 3)):
        first = client.profile({"action": "train", "device": device, "collection_id": a})
        assert first["samples"] == sample_count
        source = {"kind": "collection", "collection_id": a}
        file = directory / f"{device}-portable.json"
        client.profile({"action": "export", "device": device, "model": source, "path": str(file)})
        assert "private fixture sentence" not in file.read_text(encoding="utf-8")
        assert "records" not in json.loads(file.read_text(encoding="utf-8"))
        model = {"kind": "file", "path": str(file)}
        assert client.profile({"action": "inspect", "device": device, "model": model}) == first

        # Import the profile into another dataset and refine it using that dataset's rounds.
        imported = client.profile({"action": "import", "device": device, "collection_id": b, "path": str(file)})
        assert imported["samples"] == sample_count
        installed = {"kind": "collection", "collection_id": b}
        fit = {"action": "train", "device": device, "collection_id": b, "base": installed}
        tuned = client.profile(fit)
        assert tuned["samples"] == 2 * sample_count
        try:
            client.profile(fit)
        except MimetismError as error:
            assert "new" in str(error).lower()
        else:
            raise AssertionError("Refining with the same rounds should fail")
        assert client.profile({"action": "inspect", "device": device, "model": installed}) == tuned

        if device == "mouse":
            target = {"layout": LAYOUT, "task": "point", "start": START, "target": TARGET, "seed": 21}
            plan = client.plan_mouse(installed, target)
            assert plan["generator"]["kind"] == "mouse_model"
        else:
            action = ({"action": "type_text", "text": "ab", "mistakes": False} if device == "keyboard"
                      else {"action": "touch_tap", "point": START})
            recipe = {"seed": 21, "layout": LAYOUT, "actions": [action]}
            plan = client.profile({"action": "plan", "device": device, "model": installed, "recipe": recipe})
            assert plan["generator"]["device"] == device
            t = plan["events"]
            assert t[0]["t_us"] == (400_000 if device == "keyboard" else 500_000)
            if device == "keyboard":
                assert t[1]["t_us"] - t[0]["t_us"] == 140_000
            else:
                assert t[-1]["t_us"] - t[0]["t_us"] == 200_000
        assert client.dry_run(plan)["status"] == "completed"
        reset = client.profile({"action": "train", "device": device, "collection_id": b})
        assert reset["samples"] == sample_count

    imported = directory / "keyboard-portable.json"
    try:
        client.profile({"action": "import", "device": "touch", "collection_id": b, "path": str(imported)})
    except MimetismError as error:
        assert "Keyboard profile" in str(error)
    else:
        raise AssertionError("A mismatched profile kind was accepted")

    cli = directory / "request.json"
    result = directory / "result.json"
    write_json(cli, {"action": "inspect", "device": "keyboard", "model": {"kind": "file", "path": str(imported)}})
    subprocess.run([exe, "profile", cli, result], check=True, timeout=15)
    assert json.loads(result.read_text(encoding="utf-8"))["samples"] == 3
    print("Mouse, keyboard, and touch profile round trips, fitting, planning, and CLI passed.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, help="Test a prebuilt Windows app.")
    args = parser.parse_args()
    if args.exe is None:
        subprocess.run(["cargo", "build", "--locked"], cwd=ROOT, check=True)
    exe = (args.exe or ROOT / "target/debug/mimetism.exe").resolve()
    with tempfile.TemporaryDirectory(prefix="mimetism-profiles-") as path:
        exercise(exe, Path(path))


if __name__ == "__main__":
    main()
