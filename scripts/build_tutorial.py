#!/usr/bin/env python3
"""Собрать отдельный сайт учебника (docs/tutorial) в site-tutorial/.

Запуск из v01/:
    python scripts/build_tutorial.py

Использует собственный конфиг mkdocs.tutorial.yml и не трогает основной
сайт справочника (mkdocs.yml / site/).
"""
from __future__ import annotations

import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def main() -> int:
    cmd = [sys.executable, "-m", "mkdocs", "build", "-f", "mkdocs.tutorial.yml"]
    print(" ".join(cmd))
    return subprocess.call(cmd, cwd=ROOT)


if __name__ == "__main__":
    raise SystemExit(main())
