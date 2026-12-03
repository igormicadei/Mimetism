"""Build the Windows runtime once and package it for Python and Node."""

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-pc-windows-msvc"
BINARY = "mimetism.exe"


def build_runtime(target_dir: Path, *, features: str | None = None) -> Path:
    """Compile the native runtime with the CRT linked into the executable."""
    env = os.environ.copy()
    env["CARGO_ENCODED_RUSTFLAGS"] = "-C\x1ftarget-feature=+crt-static"
    command = [
        "cargo",
        "build",
        "--release",
        "--locked",
        "--bin",
        "mimetism",
        "--target",
        TARGET,
        "--target-dir",
        str(target_dir),
    ]
    if features:
        command.extend(["--features", features])
    subprocess.run(command, cwd=ROOT, env=env, check=True)
    return target_dir / TARGET / "release" / BINARY


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out-dir", type=Path, default=ROOT / "dist")
    args = parser.parse_args()
    if sys.platform != "win32":
        parser.error(
            "The SDK runtime is built on Windows with the Rust MSVC toolchain."
        )
    npm = shutil.which("npm.cmd")
    if npm is None:
        parser.error("Install Node.js and npm to build the TypeScript package.")

    with tempfile.TemporaryDirectory(prefix="mimetism-packages-") as temporary:
        stage = Path(temporary)
        target_dir = stage / "target"
        binary = build_runtime(target_dir)
        wheel_project = stage / "python"
        node_project = stage / "typescript"
        outputs = stage / "output"
        outputs.mkdir()
        shutil.copytree(
            ROOT / "packages/python",
            wheel_project,
            ignore=shutil.ignore_patterns("__pycache__", "*.egg-info", "_bin", "build"),
        )
        shutil.copytree(
            ROOT / "packages/typescript",
            node_project,
            ignore=shutil.ignore_patterns("node_modules", "dist", "bin"),
        )
        for folder in (
            wheel_project / "src/mimetism/_bin",
            node_project / "bin",
        ):
            folder.mkdir()
            shutil.copyfile(binary, folder / BINARY)
        subprocess.run(
            [
                sys.executable,
                "-m",
                "pip",
                "wheel",
                "--no-deps",
                "--wheel-dir",
                str(outputs),
                ".",
            ],
            cwd=wheel_project,
            check=True,
        )
        subprocess.run(
            [npm, "ci", "--ignore-scripts", "--no-audit", "--no-fund"],
            cwd=node_project,
            check=True,
        )
        subprocess.run([npm, "run", "build"], cwd=node_project, check=True)
        subprocess.run(
            [npm, "pack", "--ignore-scripts", "--pack-destination", "../output"],
            cwd=node_project,
            check=True,
        )

        args.out_dir.mkdir(parents=True, exist_ok=True)
        for artifact in sorted(outputs.iterdir()):
            print(shutil.copy2(artifact, args.out_dir))


if __name__ == "__main__":
    main()
