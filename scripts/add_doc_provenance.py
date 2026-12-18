"""Inject git provenance (last-commit date + hash) into built doc pages.

Runs after ``sync_docs_site.py`` and before ``mkdocs build``. Source pages may
contain ``<!--@updated-->`` and ``<!--@commit-->`` markers; this script replaces
them with the date and commit link of the last commit that touched the source
file, so freshness metadata is never hand-maintained.

Example:

    python scripts/sync_docs_site.py
    python scripts/add_doc_provenance.py
    python -m mkdocs build --strict
"""

from __future__ import annotations

import re
import subprocess
from pathlib import Path

from sync_docs_site import BUILD, ROOT, ROUTE_MAP, find_en_source, find_ru_source

REPO_URL = "https://github.com/eoshipnyagov/Skadi-Language"
UPDATED = re.compile(r"<!--@updated-->")
COMMIT = re.compile(r"<!--@commit-->")


def last_commit(source: Path) -> tuple[str, str, str] | None:
    cmd = [
        "git",
        "-C",
        str(ROOT),
        "log",
        "-1",
        "--format=%h%x09%ad%x09%H",
        "--date=short",
        "--",
        str(source),
    ]
    try:
        proc = subprocess.run(cmd, capture_output=True, text=True, check=True)
    except (OSError, subprocess.CalledProcessError):
        return None
    parts = proc.stdout.strip().split("\t")
    if len(parts) != 3 or not parts[0]:
        return None
    return parts[0], parts[1], parts[2]


def inject(path: Path, source: Path) -> bool:
    text = path.read_text(encoding="utf-8")
    if UPDATED.search(text) is None and COMMIT.search(text) is None:
        return False

    info = last_commit(source)
    if info is None:
        updated = "—"
        commit = "—"
    else:
        short, date, full = info
        updated = f'<time datetime="{date}">{date}</time>'
        commit = f'<a href="{REPO_URL}/commit/{full}">{short}</a>'

    text = UPDATED.sub(updated, text)
    text = COMMIT.sub(commit, text)
    path.write_text(text, encoding="utf-8")
    return True


def build_targets() -> dict[Path, Path]:
    targets: dict[Path, Path] = {}
    for route, ru_rel in ROUTE_MAP:
        ru_source = find_ru_source(ru_rel)
        targets[BUILD / f"{route}.md"] = ru_source
        en_source = find_en_source(ru_rel)
        if en_source is not None:
            targets[BUILD / f"{route}.en.md"] = en_source
    return targets


def main() -> int:
    injected = 0
    for target, source in build_targets().items():
        if target.is_file() and inject(target, source):
            injected += 1
    print(f"Injected provenance into {injected} pages.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
