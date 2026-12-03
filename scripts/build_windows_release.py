"""Build the portable Windows x64 Mimetism release archive and its checksum."""

import argparse
import hashlib
import sys
import tempfile
import tomllib
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

from build_packages import ROOT, build_runtime


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out-dir", type=Path, default=ROOT / "dist")
    options = parser.parse_args()
    if sys.platform != "win32":
        parser.error("Build the portable app on Windows with Rust MSVC.")

    with (ROOT / "Cargo.toml").open("rb") as cargo:
        version = tomllib.load(cargo)["package"]["version"]
    executable = build_runtime(ROOT / "target/mcp-bundle", features="mcp")
    options.out_dir.mkdir(parents=True, exist_ok=True)
    name = f"mimetism-{version}-windows-x64.zip"
    destination = options.out_dir / name
    instructions = (
        f"Mimetism {version} for Windows x64\n\n"
        "Extract the archive and open mimetism.exe. In Collect data, choose New collection "
        "or a saved collection. Capture mouse, typing, or touch exercises. In Train model, "
        "choose a device and train a fresh profile or import a saved profile and fine-tune it "
        "with new rounds. Use Export profile to share the fitted profile.\n\n"
        "The same executable runs the CLI and the stdio MCP server.\n"
        "https://igormicadei.github.io/Mimetism/en/profiles.html\n"
    )
    with tempfile.TemporaryDirectory(prefix="mimetism-release-", dir=options.out_dir) as stage:
        archive = Path(stage) / name
        with ZipFile(archive, "w", ZIP_DEFLATED) as bundle:
            bundle.write(executable, "mimetism.exe")
            bundle.writestr("START-HERE.txt", instructions)
        checksum = hashlib.sha256(archive.read_bytes()).hexdigest()
        digest_file = Path(stage) / (name + ".sha256")
        digest_file.write_text(f"{checksum}  {name}\n", encoding="ascii")
        archive.replace(destination)
        digest_file.replace(destination.with_suffix(".zip.sha256"))
    print(destination.resolve())


if __name__ == "__main__":
    main()
