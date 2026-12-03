"""Check README links and match the live Pages site to the local Carbon build."""

import argparse
import hashlib
import json
import re
from pathlib import Path
from urllib.parse import urljoin, urlsplit
from urllib.request import Request, urlopen

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / ".documentation/site"
PAGES_PREFIX = "https://igormicadei.github.io/Mimetism/"
RELEASE_API = "https://api.github.com/repos/igormicadei/Mimetism/releases/tags/v0.2.0"
ENTRY_POINTS = (
    "en/overview.html",
    "pt-BR/overview.html",
    "en/mcp.html",
    "pt-BR/mcp.html",
    "en/profiles.html",
    "pt-BR/profiles.html",
    "llms.txt",
    "api.json",
)


def check_readme() -> None:
    readme = (ROOT / "README.md").read_text(encoding="utf-8")
    if "Trojan:Win32/Bearfoos.B!ml" not in readme or "Do not restore or run" not in readme:
        raise ValueError("README is missing the current Windows release notice.")
    links = re.findall(r"\]\(([^)]+)\)", readme)
    for link in links:
        url = urlsplit(link)
        if not url.scheme and url.path and not (ROOT / url.path).is_file():
            raise ValueError(f"Missing README link target: {link}")

    for entry_point in ENTRY_POINTS:
        if PAGES_PREFIX + entry_point not in links:
            raise ValueError(f"README is missing the Pages link for {entry_point}.")


def check_release_status() -> None:
    request = Request(
        RELEASE_API,
        headers={"Accept": "application/vnd.github+json", "User-Agent": "Mimetism release status check"},
    )
    with urlopen(request, timeout=15) as response:
        release = json.load(response)
    if release.get("assets"):
        raise ValueError("The quarantined v0.2.0 release must not have downloadable assets.")
    body = release.get("body", "")
    if "Microsoft Defender" not in body or "Do not run" not in body:
        raise ValueError("The v0.2.0 release is missing the Defender quarantine notice.")


def check_build() -> bytes:
    manifest_bytes = (SITE / "manifest.json").read_bytes()
    manifest = json.loads(manifest_bytes)
    for name, expected in manifest["files"].items():
        actual = hashlib.sha256((SITE / name).read_bytes()).hexdigest()
        if actual != expected:
            raise ValueError(f"Generated documentation differs from its manifest: {name}")
    return manifest_bytes


def check_deployment(manifest: bytes) -> None:
    for name in ("manifest.json", *ENTRY_POINTS):
        request = Request(urljoin(PAGES_PREFIX, name), headers={"Cache-Control": "no-cache"})
        with urlopen(request, timeout=15) as response:
            actual = response.read()
        expected = manifest if name == "manifest.json" else (SITE / name).read_bytes()
        if actual != expected:
            raise ValueError(f"Live Pages differs from the verified local build: {name}")
    check_release_status()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--deployed", action="store_true", help="Verify live GitHub Pages.")
    args = parser.parse_args()
    check_readme()
    manifest = check_build()
    if args.deployed:
        check_deployment(manifest)
    print("Documentation checks passed.")


if __name__ == "__main__":
    main()
