from __future__ import annotations

from pathlib import Path
import re
import sys


ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts" / "release"))
from package_release import workspace_version


CURRENT_FACING_FILES = (
    "README.md",
    "docs/SKADI_DOCS_USER_RU.md",
    "docs/SKADI_INSTALLATION_RU.md",
    "docs/SKADI_TUTORIAL_RU.md",
    "docs-en/SKADI_DOCS_USER_EN.md",
    "docs-en/SKADI_INSTALLATION_EN.md",
    "docs-en/SKADI_TUTORIAL_EN.md",
    "tools/skadi-cli/README.md",
)


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def main() -> int:
    version = workspace_version()
    errors: list[str] = []
    escaped = re.escape(version)

    lock = read(ROOT / "Cargo.lock")
    for package in ("skadi-compiler", "skadi-cli"):
        match = re.search(
            rf'(?ms)^name = "{re.escape(package)}"\nversion = "([^"]+)"',
            lock,
        )
        if match is None:
            errors.append(f"Cargo.lock has no versioned package {package!r}")
        elif match.group(1) != version:
            errors.append(
                f"Cargo.lock package {package!r} is {match.group(1)}, expected {version}"
            )

    workflow = read(ROOT / ".github" / "workflows" / "release.yml")
    if re.search(rf'(?m)^\s+default:\s*["\']?v?{escaped}["\']?\s*$', workflow):
        errors.append("release workflow hardcodes the current version as a default")

    for name in CURRENT_FACING_FILES:
        path = ROOT / name
        if not path.is_file():
            errors.append(f"missing current-facing file {name}")
            continue
        text = read(path)
        if re.search(rf"(?<!\d){escaped}(?!\d)", text):
            errors.append(f"{name} hardcodes the current version {version}")

    if errors:
        for error in errors:
            print(f"ERROR: {error}")
        return 1
    print(
        f"Version consistency check passed: Cargo workspace version {version}; "
        f"{len(CURRENT_FACING_FILES)} current-facing files are versionless"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
