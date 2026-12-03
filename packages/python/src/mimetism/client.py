import json
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from tempfile import TemporaryFile
from threading import Event
from typing import Any

from .types import (
    CollectionInfo,
    CollectionManifest,
    CollectionOptions,
    Layout,
    ModelInfo,
    ModelSource,
    MouseTarget,
    MouseValidation,
    Plan,
    PlanBundle,
    PlanSummary,
    PlaybackReport,
    Point,
    Recipe,
    Timeline,
)

PathInput = str | os.PathLike[str]


class MimetismError(RuntimeError):
    """The native runtime could not complete an SDK request."""


class Mimetism:
    """Access the bundled Mimetism runtime. Relative paths use the current directory."""

    def __init__(
        self, *, data_dir: PathInput | None = None, executable: PathInput | None = None
    ):
        bundled = Path(__file__).with_name("_bin") / "mimetism.exe"
        self.executable = Path(
            executable if executable is not None else bundled
        ).absolute()
        self.data_dir = None if data_dir is None else str(Path(data_dir).absolute())

    def _command(self, *args: str) -> list[str]:
        if sys.platform != "win32":
            raise MimetismError("Mimetism needs Windows.")
        if not self.executable.is_file():
            raise MimetismError(f"Mimetism runtime is missing at {self.executable}")
        return [str(self.executable), *args]

    def launch_app(self) -> subprocess.Popen[bytes]:
        """Open the Windows collection, training and inference workspace."""
        args = [] if self.data_dir is None else ["--data-dir", self.data_dir]
        try:
            return subprocess.Popen(
                self._command(*args),
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )
        except OSError as error:
            raise MimetismError(f"Could not launch Mimetism: {error}") from error

    def _request(
        self, op: str, *, cancel: Event | None = None, **params: object
    ) -> Any:
        payload = (
            json.dumps(
                {"protocol_version": 1, "op": op, **params},
                allow_nan=False,
                separators=(",", ":"),
            ).encode("utf-8")
            + b"\n"
        )
        with TemporaryFile() as errors:
            try:
                with subprocess.Popen(
                    self._command("sdk"),
                    stdin=subprocess.PIPE,
                    stdout=subprocess.PIPE,
                    stderr=errors,
                    creationflags=subprocess.CREATE_NO_WINDOW,
                ) as child:
                    if op == "play":
                        output = self._play_request(child, payload, cancel)
                    else:
                        output, _ = child.communicate(payload)
            except OSError as error:
                raise MimetismError(f"Could not run Mimetism: {error}") from error
            errors.seek(0)
            details = errors.read().decode("utf-8", errors="replace").strip()
        if child.returncode != 0:
            raise MimetismError(
                details or f"Mimetism exited with code {child.returncode}"
            )
        try:
            response = json.loads(output)
        except (ValueError, UnicodeError) as error:
            raise MimetismError(
                "The process did not return an SDK response."
            ) from error
        if not isinstance(response, dict) or response.get("protocol_version") != 1:
            raise MimetismError(
                "The runtime returned an unsupported SDK protocol version."
            )
        if not response.get("ok"):
            raise MimetismError(
                response.get("error") or "Mimetism rejected the request."
            )
        return response["result"]

    @staticmethod
    def _play_request(
        child: subprocess.Popen, payload: bytes, cancel: Event | None
    ) -> bytes:
        assert child.stdin is not None and child.stdout is not None
        child.stdin.write(payload)
        child.stdin.flush()
        with ThreadPoolExecutor(max_workers=1) as worker:
            result = worker.submit(child.stdout.read)
            try:
                while True:
                    if (
                        cancel is not None
                        and cancel.is_set()
                        and not child.stdin.closed
                    ):
                        child.stdin.close()
                    try:
                        return result.result(timeout=0.05)
                    except TimeoutError:
                        continue
            except KeyboardInterrupt:
                child.stdin.close()
                raise

    def list_collections(self) -> list[CollectionManifest]:
        return self._request("list_collections", data_dir=self.data_dir)

    def create_collection(
        self, name: str, options: CollectionOptions
    ) -> CollectionManifest:
        return self._request(
            "create_collection", name=name, options=options, data_dir=self.data_dir
        )

    def collection(self, collection_id: str) -> CollectionInfo:
        return self._request(
            "collection", collection_id=collection_id, data_dir=self.data_dir
        )

    def export_collection(self, collection_id: str, path: PathInput) -> None:
        self._request(
            "export_collection",
            collection_id=collection_id,
            path=os.fspath(path),
            data_dir=self.data_dir,
        )

    def train_mouse(self, collection_id: str) -> ModelInfo:
        return self._request(
            "train_mouse", collection_id=collection_id, data_dir=self.data_dir
        )

    def mouse_model(
        self, model: ModelSource, *, layout: Layout | None = None
    ) -> ModelInfo:
        return self._request(
            "mouse_model", model=model, layout=layout, data_dir=self.data_dir
        )

    def plan_mouse(self, model: ModelSource, target: MouseTarget) -> Timeline:
        return self._request(
            "plan_mouse", model=model, target=target, data_dir=self.data_dir
        )

    def validate_mouse(
        self,
        model: ModelSource,
        *,
        layout: Layout | None = None,
        rounds: int | None = None,
        seed: int | None = None,
    ) -> MouseValidation:
        return self._request(
            "validate_mouse",
            model=model,
            layout=layout,
            rounds=rounds,
            seed=seed,
            data_dir=self.data_dir,
        )

    def saved_inference_plans(
        self, collection_id: str, *, layout: Layout | None = None
    ) -> PlanBundle:
        return self._request(
            "saved_inference_plans",
            collection_id=collection_id,
            layout=layout,
            data_dir=self.data_dir,
        )

    def layout(self) -> Layout:
        return self._request("layout")

    def cursor_position(self) -> Point:
        return self._request("cursor_position")

    def example_recipe(self) -> Recipe:
        return self._request("example_recipe")

    def plan(self, recipe: Recipe) -> Timeline:
        return self._request("plan", recipe=recipe)

    def load_plan(self, path: PathInput) -> Plan:
        return self._request("load_plan", path=os.fspath(path))

    def save_plan(self, plan: Plan, path: PathInput) -> None:
        self._request("save_plan", plan=plan, path=os.fspath(path))

    def inspect(
        self, plan: Plan | PathInput, *, round: int | None = None
    ) -> list[PlanSummary]:
        return self._request("inspect", plan=_plan_source(plan), round=round)

    def dry_run(
        self, plan: Plan | PathInput, *, round: int | None = None
    ) -> PlaybackReport:
        return self._request("dry_run", plan=_plan_source(plan), round=round)

    def play(
        self,
        plan: Plan | PathInput,
        *,
        window_title: str,
        round: int | None = None,
        cancel: Event | None = None,
    ) -> PlaybackReport:
        """Dispatch to a visible foreground Windows window. Set cancel to release held inputs."""
        return self._request(
            "play",
            plan=_plan_source(plan),
            window_title=window_title,
            round=round,
            cancel=cancel,
        )


def _plan_source(plan: Plan | PathInput) -> Plan | str:
    return plan if isinstance(plan, dict) else os.fspath(plan)
