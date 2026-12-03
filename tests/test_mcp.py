"""Exercise Mimetism as an MCP host and verify the packaged launch command."""

import argparse
import itertools
import json
import queue
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path
from uuid import uuid4
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
TIMEOUT = 8


class Session:
    def __init__(self, command):
        self.ids = itertools.count(1)
        self.incoming = queue.Queue()
        self.pending = {}
        self.child = subprocess.Popen(
            command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf-8"
        )
        threading.Thread(target=self._read, daemon=True).start()

    def _read(self):
        try:
            for line in self.child.stdout:
                self.incoming.put(json.loads(line))
            self.incoming.put(RuntimeError("MCP stdout closed before a response"))
        except Exception as error:
            self.incoming.put(error)

    def __enter__(self):
        return self

    def __exit__(self, kind, _error, _traceback):
        self.child.stdin.close()
        try:
            status = self.child.wait(timeout=TIMEOUT)
            if kind is None:
                assert status == 0, status
        except subprocess.TimeoutExpired:
            self.child.kill()
            self.child.wait(timeout=TIMEOUT)
            if kind is None:
                raise
        finally:
            self.child.stdout.close()

    def send(self, method, params):
        request_id = None if method.startswith("notifications/") else next(self.ids)
        message = {"jsonrpc": "2.0", "method": method, "params": params}
        if request_id is not None:
            message["id"] = request_id
        self.child.stdin.write(json.dumps(message) + "\n")
        self.child.stdin.flush()
        return request_id

    def receive(self, request_id):
        while request_id not in self.pending:
            message = self.incoming.get(timeout=TIMEOUT)
            if isinstance(message, Exception):
                raise message
            if "id" in message:
                self.pending[message["id"]] = message
        return self.pending.pop(request_id)

    def connect(self, protocol):
        response = self.receive(self.send("initialize", {
            "protocolVersion": protocol,
            "clientInfo": {"name": "mimetism-smoke", "version": "1"},
            "capabilities": {},
        }))["result"]
        assert response["protocolVersion"] == protocol
        assert response["serverInfo"]["name"] == "mimetism"
        assert "tools" in response["capabilities"]
        self.send("notifications/initialized", {})

    def call(self, name, /, **arguments):
        response = self.receive(self.send("tools/call", {
            "name": name,
            "arguments": arguments,
        }))
        result = response["result"]
        assert not result.get("isError"), result
        content = json.loads(result["content"][0]["text"])
        assert result.get("structuredContent", content) == content
        return content["result"]


def schema_refs(value):
    if isinstance(value, dict):
        if "$ref" in value:
            yield value["$ref"]
        for child in value.values():
            yield from schema_refs(child)
    elif isinstance(value, list):
        for child in value:
            yield from schema_refs(child)


def test_catalog(client):
    response = client.receive(client.send("tools/list", {}))["result"]
    tools = {tool["name"]: tool for tool in response["tools"]}
    expected = {
        "layout", "cursor_position", "example_recipe", "plan", "inspect",
        "dry_run", "play", "load_plan", "save_plan", "launch_app", "profile",
        "list_collections", "create_collection", "collection", "export_collection",
        "train_mouse", "mouse_model", "plan_mouse", "validate_mouse",
        "saved_inference_plans",
    }
    assert set(tools) == expected
    for tool in tools.values():
        assert tool["description"]
        schema = tool["inputSchema"]
        assert schema["type"] == "object"
        assert "op" not in schema["properties"]
        for ref in schema_refs(schema):
            assert ref.removeprefix("#/$defs/") in schema["$defs"], ref
    assert tools["play"]["annotations"]["destructiveHint"]
    assert tools["dry_run"]["annotations"]["readOnlyHint"]
    assert tools["play"]["inputSchema"]["required"] == ["plan", "window_title"]
    assert tools["plan"]["inputSchema"]["$defs"]["Recipe"]["properties"]["actions"]["maxItems"] == 256

    invalid = client.receive(client.send("tools/call", {"name": "plan", "arguments": {"op": "play"}}))
    assert invalid["result"]["isError"]
    unknown = client.receive(client.send("tools/call", {"name": "missing-tool"}))
    assert unknown["error"]["code"] == -32601


def test_models(client, root, executable):
    sys.path.insert(0, str(ROOT / "packages/python/src"))
    from sdk_python import CONDITION, LAYOUT, OPTIONS, SEED, START, TARGET, make_trials

    assert client.call("list_collections") == []
    manifest = client.call("create_collection", name="MCP synthetic sample", options=OPTIONS)
    collection_id = manifest["collection_id"]
    folder = root / "capture" / collection_id
    make_trials(folder, collection_id)
    assert client.call("collection", collection_id=collection_id)["recognized"] == 6
    export = root / "capture.jsonl"
    client.call("export_collection", collection_id=collection_id, path=str(export))
    assert export.is_file()

    fitted = client.call("train_mouse", collection_id=collection_id)
    assert fitted["audit"]["fit_samples"] == 6
    model = {"kind": "collection", "collection_id": collection_id}
    assert client.call("profile", request={"action": "inspect", "device": "mouse", "model": model})["samples"] == 6
    assert client.call("mouse_model", model=model, layout=LAYOUT)["conditions"] == [CONDITION]
    timeline = client.call("plan_mouse", model=model, target={
        "layout": LAYOUT, "task": "point", "start": START, "target": TARGET, "seed": SEED,
    })
    assert timeline["generator"]["kind"] == "mouse_model" and timeline["seed"] == SEED
    evaluation = client.call("validate_mouse", model=model, layout=LAYOUT, rounds=3, seed=SEED)
    assert len(evaluation["bundle"]["plans"]) == 3
    assert client.call("dry_run", plan=evaluation["bundle"], round=3)["status"] == "completed"

    subprocess.run(
        [executable, "--data-dir", str(root / "capture"), "--train-mouse"], check=True, timeout=TIMEOUT
    )
    saved = client.call("saved_inference_plans", collection_id=collection_id, layout=LAYOUT)
    assert saved["bundle_version"] == 1 and saved["plans"]


def test_cancellation(client, plan, root):
    arguments = {"plan": plan, "window_title": f"Mimetism QA {uuid4()}"}
    pending = client.send("tools/call", {"name": "play", "arguments": arguments})
    time.sleep(0.25)
    duplicate = client.receive(client.send("tools/call", {"name": "play", "arguments": arguments}))
    assert "Another playback" in duplicate["result"]["content"][0]["text"]
    client.send("notifications/cancelled", {"requestId": pending, "reason": "Playback smoke test"})
    invalid_plan = dict(arguments, plan=str(root / "missing-plan.json"))
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
        reply = client.receive(client.send("tools/call", {"name": "play", "arguments": invalid_plan}))
        message = reply["result"]["content"][0]["text"]
        if "Could not read" in message:
            break
        assert "Another playback" in message, reply
        time.sleep(0.05)
    else:
        raise AssertionError("MCP cancellation did not release the playback slot")
    # The stdio host closing stdin also ends playback while waiting for a target.
    client.send("tools/call", {"name": "play", "arguments": arguments})
    time.sleep(0.25)


def exercise(command, root):
    executable = command[0]
    with Session([*command, "--data-dir", str(root / "capture")]) as client:
        client.connect("2025-06-18")
        test_catalog(client)
        assert client.call("layout")["displays"]
        assert set(client.call("cursor_position")) == {"x", "y"}
        assert client.call("example_recipe")["actions"]

        recipe = {"seed": 7, "actions": [{"action": "type_text", "text": "Mimetism", "mistakes": False}]}
        timeline = client.call("plan", recipe=recipe)
        assert timeline == client.call("plan", recipe=recipe)
        path = str(root / "example-plan.json")
        client.call("save_plan", plan=timeline, path=path)
        assert client.call("load_plan", path=path) == timeline
        assert client.call("inspect", plan=path)[0]["seed"] == recipe["seed"]
        assert client.call("dry_run", plan=timeline)["status"] == "completed"
        test_models(client, root, executable)
        test_cancellation(client, timeline, root)

    with Session(command) as client:
        client.connect("2024-11-05")
        assert client.call("plan", recipe=recipe) == timeline
    print("MCP stdio, tool schemas, planning, model and collection operations, and cancellation passed.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--exe", type=Path, help="Test an existing MCP-enabled executable.")
    source.add_argument("--bundle", type=Path, help="Test an existing Windows x64 MCP Bundle.")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="mimetism-mcp-test-") as temporary:
        root = Path(temporary)
        if args.exe:
            exercise([str(args.exe.resolve()), "mcp"], root)
            return
        archive = args.bundle
        if archive is None:
            subprocess.run(
                [sys.executable, ROOT / "scripts/build_mcp_bundle.py", "--out-dir", root],
                cwd=ROOT,
                check=True,
            )
            (archive,) = root.glob("*.mcpb")
        with ZipFile(archive) as bundle:
            manifest = json.loads(bundle.read("manifest.json"))
            entry = manifest["server"]["entry_point"]
            assert set(bundle.namelist()) == {"manifest.json", entry}
            assert entry == "server/mimetism.exe"
            bundle.extract(entry, root)
        config = manifest["server"]["mcp_config"]
        command = config["command"].replace("${__dirname}", root.as_posix())
        assert Path(command).resolve() == (root / entry).resolve()
        exercise([command, *config["args"]], root)
        print("MCP Bundle manifest and bundled binary passed.")


if __name__ == "__main__":
    main()
