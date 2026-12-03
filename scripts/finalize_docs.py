"""Apply the project stylesheet to a validated Contextory Carbon build."""

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
STYLE = ".documentation/site-overrides.css"
SITE = ROOT / ".documentation/site"


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def main() -> None:
    manifest_path = SITE / "manifest.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    if manifest.get("generator") != "software-documentation":
        raise SystemExit("Build the site with Contextory first.")

    style = (ROOT / STYLE).read_bytes()
    if manifest["sourceState"].get(STYLE) != digest(style):
        raise SystemExit("Validate and rebuild with the current project stylesheet.")

    asset = "assets/site.css"
    css_path = SITE / asset
    original = css_path.read_bytes()
    if manifest["files"].get(asset) != digest(original):
        raise SystemExit("The generated stylesheet has changed. Rebuild the site.")

    suffix = b"\n" + style
    if original.endswith(suffix):
        return

    updated = original + suffix
    css_path.write_bytes(updated)
    manifest["files"][asset] = digest(updated)
    manifest_path.write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
        newline="\n",
    )


if __name__ == "__main__":
    main()
