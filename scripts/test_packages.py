"""Install both distribution files in fresh projects and exercise the synthetic SDK fixture."""

import json
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def main():
    with (ROOT / "packages/python/pyproject.toml").open("rb") as config:
        python_version = tomllib.load(config)["project"]["version"]
    node_meta = json.loads(
        (ROOT / "packages/typescript/package.json").read_text(encoding="utf-8")
    )
    wheel = ROOT / "dist" / f"mimetism-{python_version}-py3-none-win_amd64.whl"
    tarball = ROOT / "dist" / f"{node_meta['name']}-{node_meta['version']}.tgz"
    npm = shutil.which("npm.cmd")
    if npm is None:
        raise RuntimeError("Install Node.js and npm to test the packages.")
    with tempfile.TemporaryDirectory(prefix="mimetism-sdk-test-") as directory:
        root = Path(directory)
        fixture = root / "fixture"
        py_project = root / "python"
        node_project = root / "node"
        for folder in (fixture, py_project, node_project):
            folder.mkdir()
        venv = py_project / "venv"
        subprocess.run([sys.executable, "-m", "venv", str(venv)], check=True)
        python = venv / "Scripts/python.exe"
        subprocess.run(
            [python, "-m", "pip", "install", "--no-index", "--no-deps", wheel],
            cwd=py_project,
            check=True,
        )
        py_test = shutil.copyfile(ROOT / "tests/sdk_python.py", py_project / "smoke.py")
        subprocess.run([python, py_test, fixture], cwd=py_project, check=True)

        (node_project / "package.json").write_text(
            '{"name":"sdk-test","private":true}\n', encoding="utf-8"
        )
        shutil.copyfile(tarball, node_project / "sdk.tgz")
        subprocess.run(
            [
                npm,
                "install",
                "--offline",
                "--ignore-scripts",
                "--no-audit",
                "--no-fund",
                "./sdk.tgz",
            ],
            cwd=node_project,
            check=True,
        )
        node_test = shutil.copyfile(
            ROOT / "tests/sdk_node.mjs", node_project / "smoke.mjs"
        )
        subprocess.run(["node", node_test, fixture], cwd=node_project, check=True)
        shutil.copyfile(ROOT / "tests/sdk_types.ts", node_project / "consumer.ts")
        version = node_meta["devDependencies"]["typescript"]
        subprocess.run(
            [
                npm,
                "exec",
                "--offline",
                "--yes",
                f"--package=typescript@{version}",
                "--",
                "tsc",
                "--strict",
                "--noEmit",
                "--module",
                "Node16",
                "--target",
                "ES2022",
                "--lib",
                "ES2022",
                "consumer.ts",
            ],
            cwd=node_project,
            check=True,
        )


if __name__ == "__main__":
    main()
