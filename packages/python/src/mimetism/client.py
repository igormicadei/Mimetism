"""PT-BR: Cliente Python para o executável Mimetism e seu protocolo de solicitações.

EN: Python client for the Mimetism executable and its request protocol.
"""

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
    ProfileInfo,
    ProfileRequest,
    Recipe,
    Timeline,
)

PathInput = str | os.PathLike[str]


class MimetismError(RuntimeError):
    """PT-BR: O runtime Windows falhou ao iniciar, recusou uma solicitação ou retornou uma resposta inválida.

    EN: The Windows runtime failed to start, rejected a request, or returned an invalid response.
    """


class Mimetism:
    """PT-BR: Use o runtime Windows com caminhos resolvidos a partir do diretório atual do chamador.

    EN: Invoke the Windows runtime using paths resolved from the caller's working directory.
    """

    def __init__(
        self, *, data_dir: PathInput | None = None, executable: PathInput | None = None
    ):
        """PT-BR: Configure um diretório opcional de coleções e um executável alternativo. O padrão é o runtime Windows incluído no pacote.

        EN: Configure an optional collection directory and executable override. The Windows runtime bundled with the package is the default.
        """
        bundled = Path(__file__).with_name("_bin") / "mimetism.exe"
        self.executable = Path(
            executable if executable is not None else bundled
        ).absolute()
        self.data_dir = None if data_dir is None else str(Path(data_dir).absolute())

    def _command(self, *args: str) -> list[str]:
        """PT-BR: Verifique se o executável existe no Windows antes de preparar a chamada do subprocesso.

        EN: Check that the executable exists on Windows before preparing the subprocess invocation.
        """
        if sys.platform != "win32":
            raise MimetismError("Mimetism needs Windows.")
        if not self.executable.is_file():
            raise MimetismError(f"Mimetism runtime is missing at {self.executable}")
        return [str(self.executable), *args]

    def launch_app(self) -> subprocess.Popen[bytes]:
        """PT-BR: Abra o ambiente de captura, treino de mouse e inferência. Retorne um identificador do processo sem aguardar o encerramento.

        EN: Open the desktop workspace for capture, mouse training, and inference. Return a process handle without waiting for exit.
        """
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
        """PT-BR: Envie uma solicitação de protocolo a um processo filho e decodifique o resultado. Mantenha a entrada da reprodução aberta para cancelamento.

        EN: Send one protocol request to a child process and decode its result. Keep playback input open for cancellation.
        """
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
        """PT-BR: Aguarde a resposta da reprodução e feche a entrada quando houver sinal de cancelamento.

        EN: Wait for the playback reply and close the input pipe when cancellation is signaled.
        """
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
        """PT-BR: Liste os manifestos no diretório de dados configurado ou padrão do Windows.

        EN: List collection manifests in the configured or default Windows data root.
        """
        return self._request("list_collections", data_dir=self.data_dir)

    def create_collection(
        self, name: str, options: CollectionOptions
    ) -> CollectionManifest:
        """PT-BR: Crie uma coleção com o nome, exercícios e arranjo de telas informados. Retorne seu manifesto.

        EN: Create a named collection with the specified tasks and display setup. Return its manifest.
        """
        return self._request(
            "create_collection", name=name, options=options, data_dir=self.data_dir
        )

    def collection(self, collection_id: str) -> CollectionInfo:
        """PT-BR: Leia uma coleção por ID e retorne manifesto, sessões, contagens e auditoria.

        EN: Read a collection by ID and return its manifest, sessions, counts, and audit.
        """
        return self._request(
            "collection", collection_id=collection_id, data_dir=self.data_dir
        )

    def export_collection(self, collection_id: str, path: PathInput) -> None:
        """PT-BR: Grave a coleção selecionada em um arquivo JSON Lines no caminho informado.

        EN: Write the selected collection to a JSON Lines file at the given path.
        """
        self._request(
            "export_collection",
            collection_id=collection_id,
            path=os.fspath(path),
            data_dir=self.data_dir,
        )

    def profile(self, request: ProfileRequest) -> ProfileInfo | Timeline:
        """PT-BR: Treine, importe, exporte, consulte ou use um perfil pessoal de entrada.

        EN: Train, import, export, inspect, or use a personal input profile.
        """
        return self._request("profile", request=request, data_dir=self.data_dir)

    def train_mouse(self, collection_id: str) -> ModelInfo:
        """PT-BR: Ajuste um perfil de mouse a partir da coleção, salve-o e retorne os metadados.

        EN: Fit a mouse profile from the collection, save it, and return its metadata.
        """
        return self._request(
            "train_mouse", collection_id=collection_id, data_dir=self.data_dir
        )

    def mouse_model(
        self, model: ModelSource, *, layout: Layout | None = None
    ) -> ModelInfo:
        """PT-BR: Leia os metadados do perfil. Ao informar um arranjo, retorne também as condições ajustadas disponíveis para ele.

        EN: Read profile metadata. A supplied layout also returns the available fitted conditions for it.
        """
        return self._request(
            "mouse_model", model=model, layout=layout, data_dir=self.data_dir
        )

    def plan_mouse(self, model: ModelSource, target: MouseTarget) -> Timeline:
        """PT-BR: Gere uma sequência de mouse ajustada a partir de um modelo e de um alvo em pixels físicos.

        EN: Generate a fitted mouse timeline from a model and a target in physical desktop pixels.
        """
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
        """PT-BR: Avalie de 1 a 50 rodadas com semente pelas regras do jogo e retorne resultados e planos.

        EN: Score a seeded batch of 1 to 50 modeled rounds against the game rules and return outcomes and plans.
        """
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
        """PT-BR: Leia as sequências de validação salvas. Informe um arranjo compatível para recuperar um relatório antigo.

        EN: Read a collection's saved validation timelines. Supply a matching layout when recovering a legacy report.
        """
        return self._request(
            "saved_inference_plans",
            collection_id=collection_id,
            layout=layout,
            data_dir=self.data_dir,
        )

    def layout(self) -> Layout:
        """PT-BR: Leia a geometria, a escala e os recursos de toque das telas atuais do Windows.

        EN: Read the current Windows display geometry, scaling, and touch capabilities.
        """
        return self._request("layout")

    def cursor_position(self) -> Point:
        """PT-BR: Leia a posição do cursor em pixels físicos com sinal.

        EN: Read the cursor in signed physical desktop pixels.
        """
        return self._request("cursor_position")

    def example_recipe(self) -> Recipe:
        """PT-BR: Crie uma receita de referência editável para a tela principal atual.

        EN: Create an editable baseline recipe for the current primary display.
        """
        return self._request("example_recipe")

    def plan(self, recipe: Recipe) -> Timeline:
        """PT-BR: Gere uma sequência validada a partir de uma receita ordenada com semente.

        EN: Generate a validated timeline from an ordered, seeded recipe.
        """
        return self._request("plan", recipe=recipe)

    def load_plan(self, path: PathInput) -> Plan:
        """PT-BR: Leia e valide uma sequência ou um pacote de um arquivo JSON.

        EN: Read and validate a single timeline or bundle from a JSON file.
        """
        return self._request("load_plan", path=os.fspath(path))

    def save_plan(self, plan: Plan, path: PathInput) -> None:
        """PT-BR: Valide e grave uma sequência de eventos ou um pacote em arquivo JSON.

        EN: Validate and write an event timeline or bundle to a JSON file.
        """
        self._request("save_plan", plan=plan, path=os.fspath(path))

    def inspect(
        self, plan: Plan | PathInput, *, round: int | None = None
    ) -> list[PlanSummary]:
        """PT-BR: Resuma todos os planos da entrada ou selecione um pelo número de rodada a partir de um.

        EN: Summarize every plan in the input or select one by its one-based round number.
        """
        return self._request("inspect", plan=_plan_source(plan), round=round)

    def dry_run(
        self, plan: Plan | PathInput, *, round: int | None = None
    ) -> PlaybackReport:
        """PT-BR: Execute uma sequência com relógio virtual e retorne o relatório sem enviar entradas ao desktop.

        EN: Run a timeline against a virtual clock and return its dispatch report without sending desktop input.
        """
        return self._request("dry_run", plan=_plan_source(plan), round=round)

    def play(
        self,
        plan: Plan | PathInput,
        *,
        window_title: str,
        round: int | None = None,
        cancel: Event | None = None,
    ) -> PlaybackReport:
        """PT-BR: Envie uma sequência à janela Windows identificada em primeiro plano. Sinalize cancelamento para parar e tentar soltar entradas ativas.

        EN: Send a timeline to the named foreground Windows window. Signal cancellation to stop and attempt releases.
        """
        return self._request(
            "play",
            plan=_plan_source(plan),
            window_title=window_title,
            round=round,
            cancel=cancel,
        )


def _plan_source(plan: Plan | PathInput) -> Plan | str:
    """PT-BR: Passe um plano em memória ou converta um valor de caminho em texto.

    EN: Pass an inline plan through or resolve a path-like value to a file path string.
    """
    return plan if isinstance(plan, dict) else os.fspath(plan)
