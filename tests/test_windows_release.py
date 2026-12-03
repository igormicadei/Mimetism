"""Verify the checksum and exercise the engine in the portable Windows ZIP."""

import argparse
import hashlib
import sys
import tempfile
import tomllib
from pathlib import Path
from urllib.request import urlretrieve
from zipfile import ZipFile

from test_profiles import ROOT, exercise


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, help="Check a locally built archive.")
    args = parser.parse_args()
    with (ROOT / "Cargo.toml").open("rb") as cargo:
        version = tomllib.load(cargo)["package"]["version"]
    name = f"mimetism-{version}-windows-x64.zip"
    with tempfile.TemporaryDirectory(prefix="mimetism-release-verify-") as directory:
        root = Path(directory)
        if args.archive:
            archive = args.archive.resolve()
        else:
            archive = root / name
            url = f"https://github.com/igormicadei/Mimetism/releases/download/v{version}/{name}"
            urlretrieve(url, archive)
            urlretrieve(url + ".sha256", archive.with_suffix(".zip.sha256"))
        expected, file_name = archive.with_suffix(".zip.sha256").read_text(encoding="ascii").split()
        assert file_name == name
        assert hashlib.sha256(archive.read_bytes()).hexdigest() == expected
        with ZipFile(archive) as bundle:
            assert set(bundle.namelist()) == {"mimetism.exe", "START-HERE.txt"}
            assert bundle.testzip() is None
            assert f"Mimetism {version}" in bundle.read("START-HERE.txt").decode("utf-8")
            bundle.extract("mimetism.exe", root)
        exercise(root / "mimetism.exe", root)
    print("Portable Windows archive checksum and bundled profile operations passed.")


if __name__ == "__main__":
    if sys.platform != "win32":
        raise SystemExit("The portable app smoke test requires Windows.")
    main()
