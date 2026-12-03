"""Run against a wheel installed in an isolated environment."""

import json
import shutil
import subprocess
import sys
from pathlib import Path
from threading import Event
from uuid import uuid4

from mimetism import Mimetism, MimetismError

SEED = 2**64 - 1
BOUNDS = {"left": 0, "top": 0, "right": 1200, "bottom": 850}
LAYOUT = {
    "outputs": 1,
    "displays": [
        {
            "device": "SDK test",
            "name": "SDK test",
            "bounds": BOUNDS,
            "primary": True,
            "dpi": 96,
            "rotation_degrees": 0,
            "refresh_hz": 60,
            "digitizers": [],
        },
    ],
}
OPTIONS = {"setup": "single", "tasks": ["point"], "displays": {}}
TARGET = {"left": 700, "top": 360, "right": 780, "bottom": 422}
START = {"x": 140, "y": 245}
CONDITION = {"task": "point", "from": 0, "to": 0}


def write_json(path, value):
    path.write_text(json.dumps(value) + "\n", encoding="utf-8")


def make_trials(collection_path, collection_id):
    layout_key = "synthetic-sdk-layout"
    for session in range(2):
        session_id = str(uuid4())
        folder = collection_path / "sessions" / session_id
        folder.mkdir()
        write_json(
            folder / "session.json",
            {
                "schema_version": 1,
                "collector_version": "sdk test",
                "session_id": session_id,
                "collection_id": collection_id,
                "started_unix_ms": session + 1,
                "qpc_origin": 0,
                "qpc_frequency": 1_000_000,
                "layout_key": layout_key,
                "layout": LAYOUT,
                "settings": {},
            },
        )
        for seed in range(3):
            trial_id = str(uuid4())
            start = {"x": 150 + 50 * seed, "y": 155 + 40 * seed}
            end = {"x": 740, "y": 391}
            cue = 100_000 + seed * 1_000_000
            press = cue + 560_000
            trial = {
                "seed": seed,
                "condition": CONDITION,
                "start": start,
                "target": TARGET,
                "requested_end": end,
                "target_dip": 80,
                "start_zone": 0,
                "target_zone": 4,
                "size_class": 0,
                "variant": 0,
                "lead_us": 400_000,
                "hold_us": 800_000,
                "follow_us": 750_000,
                "prompt": "",
                "initial_text": "",
                "requested_scale": 1,
                "requested_rotation": 0,
            }
            data = {
                "trial_id": trial_id,
                "session_id": session_id,
                "layout_key": layout_key,
                "trial": trial,
                "started_us": cue - 10_000,
                "cue_us": cue,
                "finished_us": press + 300_000,
                "status": "recognized",
                "practice": False,
                "outcome": "hit",
                "events_dropped": 0,
            }
            steps = [(cue, "cue", {"cursor": start})]
            for i in range(1, 6):
                cursor = {
                    axis: start[axis] + (end[axis] - start[axis]) * i // 5
                    for axis in end
                }
                steps.append(
                    (cue + 150_000 + i * 75_000, "raw_mouse", {"cursor": cursor})
                )
            steps += [
                (press, "button_down", {"position": end, "button": "left"}),
                (press + 75_000, "button_up", {"position": end, "button": "left"}),
            ]
            records = [{"record": "trial", "data": data}]
            for seq, (t_us, kind, data) in enumerate(steps):
                records.append(
                    {
                        "record": "event",
                        "trial_id": trial_id,
                        "data": {"t_us": t_us, "seq": seq, "kind": kind, "data": data},
                    }
                )
            (folder / (trial_id + ".jsonl")).write_text(
                "".join(json.dumps(row) + "\n" for row in records),
                encoding="utf-8",
            )


def main(root):
    data_dir = root / "collections"
    client = Mimetism(data_dir=data_dir)
    assert client.executable.is_file()
    assert client.layout()["displays"]
    assert {"x", "y"} == set(client.cursor_position())
    assert client.example_recipe()["actions"]
    assert client.list_collections() == []
    created = client.create_collection("Synthetic SDK fixture", OPTIONS)
    collection_id = created["collection_id"]
    collection_path = data_dir / collection_id
    make_trials(collection_path, collection_id)
    info = client.collection(collection_id)
    assert info["usable"] == info["recognized"] == 6 and not info["warnings"]
    assert len(info["sessions"]) == 2
    client.export_collection(collection_id, root / "capture export.jsonl")
    rows = (root / "capture export.jsonl").read_text(encoding="utf-8").splitlines()
    assert sum(json.loads(row)["record"] == "trial" for row in rows) == 6

    model = client.train_mouse(collection_id)
    assert model["audit"]["fit_samples"] == 6
    assert model["holdout"]["session_split"]
    model_ref = {"kind": "collection", "collection_id": collection_id}
    assert client.profile({"action": "inspect", "device": "mouse", "model": model_ref})["samples"] == 6
    assert client.mouse_model(model_ref, layout=LAYOUT)["conditions"] == [CONDITION]
    model_file = root / "modelo de ação.json"
    shutil.copyfile(collection_path / "mouse-model.json", model_file)
    target = {
        "task": "point",
        "seed": SEED,
        "start": START,
        "target": TARGET,
        "layout": LAYOUT,
    }
    fitted = client.plan_mouse({"kind": "file", "path": str(model_file)}, target)
    assert fitted == client.plan_mouse(model_ref, target)
    assert fitted["generator"]["kind"] == "mouse_model" and fitted["seed"] == SEED
    evaluation = client.validate_mouse(model_ref, layout=LAYOUT, rounds=5, seed=SEED)
    assert len(evaluation["bundle"]["plans"]) == 5
    assert all(row["recognized"] for row in evaluation["rounds"])
    assert evaluation["bundle"]["plans"][0]["seed"] == SEED
    assert evaluation["bundle"]["plans"][1]["seed"] == 0
    assert client.dry_run(evaluation["bundle"], round=5)["status"] == "completed"
    try:
        client.dry_run(evaluation["bundle"])
    except MimetismError as error:
        assert "round" in str(error)
    else:
        raise AssertionError("Expected a bundle round selection error")
    subprocess.run(
        [client.executable, "--data-dir", str(data_dir), "--train-mouse"],
        check=True,
        timeout=15,
    )
    assert len(client.saved_inference_plans(collection_id, layout=LAYOUT)["plans"]) == 1

    recipe = {
        "seed": SEED,
        "layout": LAYOUT,
        "mouse_start": START,
        "actions": [
            {"action": "click", "target": TARGET, "follow": {"mode": "settle"}},
            {
                "action": "type_text",
                "text": "Olá 👋",
                "correction": {"after_chars": 2, "wrong_ascii": "zz"},
            },
            {
                "action": "two_finger",
                "center": {"x": 520, "y": 380},
                "span_px": 98,
                "scale": 1.5,
                "duration_ms": 240,
            },
        ],
    }
    plan = client.plan(recipe)
    path = root / "mixed plano.json"
    client.save_plan(plan, path)
    assert client.load_plan(path) == plan
    assert client.inspect(path)[0]["seed"] == SEED
    assert {e["kind"] for e in plan["events"]} >= {"mouse_move", "key", "touch_frame"}
    assert len(client.dry_run(path)["dispatches"]) == len(plan["events"])

    for mistakes, backspaces in ((True, 2), (False, 0)):
        typing = client.plan(
            {
                "seed": 7,
                "actions": [
                    {
                        "action": "type_text",
                        "text": "734900182674509123",
                        "mistakes": mistakes,
                        "keyboard_layout": "abnt2",
                        "mistake_characters": "numbers",
                    }
                ],
            }
        )
        pressed = [event["key"] for event in typing["events"] if event["down"]]
        assert sum(key.get("code") == 14 for key in pressed) == backspaces
        assert all(
            "0" <= chr(key["unit"]) <= "9"
            for key in pressed
            if key["mode"] == "unicode"
        )
        assert client.dry_run(typing)["status"] == "completed"

    words = client.plan(
        {
            "seed": 30,
            "actions": [
                {
                    "action": "type_text",
                    "text": "schedule",
                    "mistakes": True,
                    "language": "en",
                    "mistake_characters": "letters",
                }
            ],
        }
    )
    typed = "".join(
        chr(event["key"]["unit"])
        for event in words["events"]
        if event["down"] and event["key"]["mode"] == "unicode"
    )
    assert typed == "calendarschedule"

    cancel = Event()
    cancel.set()
    assert (
        client.play(plan, window_title="SDK smoke " + str(uuid4()), cancel=cancel)[
            "status"
        ]
        == "cancelled"
    )
    write_json(
        root / "fixture.json",
        {"collection_id": collection_id, "layout": LAYOUT, "target": target},
    )
    print("Python wheel passed installed SDK smoke checks")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
