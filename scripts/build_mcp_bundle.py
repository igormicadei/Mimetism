"""Build the self-contained Windows x64 Mimetism MCP Bundle."""

import argparse
import json
import sys
import tempfile
import tomllib
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

from build_packages import ROOT, build_runtime

MANIFEST = ROOT / "integrations/mcp/manifest.json"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out-dir", type=Path, default=ROOT / "dist")
    args = parser.parse_args()
    if sys.platform != "win32":
        parser.error("Build the MCP Bundle on Windows with the Rust MSVC toolchain.")

    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    with (ROOT / "Cargo.toml").open("rb") as cargo_file:
        version = tomllib.load(cargo_file)["package"]["version"]
    if manifest["version"] != version:
        parser.error("The MCP Bundle manifest version must match Cargo.toml.")

    runtime = build_runtime(ROOT / "target/mcp-bundle", features="mcp")
    args.out_dir.mkdir(parents=True, exist_ok=True)
    destination = args.out_dir / f"mimetism-{version}-win-x64.mcpb"
    with tempfile.TemporaryDirectory(prefix="mimetism-mcp-", dir=args.out_dir) as temp:
        archive = Path(temp) / destination.name
        with ZipFile(archive, "w", ZIP_DEFLATED) as bundle:
            bundle.write(MANIFEST, "manifest.json")
            bundle.write(runtime, manifest["server"]["entry_point"])
        archive.replace(destination)
    print(destination.resolve())


if __name__ == "__main__":
    main()
