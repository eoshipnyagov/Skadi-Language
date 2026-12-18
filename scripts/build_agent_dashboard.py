#!/usr/bin/env python3
"""Build the static agent dashboard from .agents/ Markdown files.

Source of truth:
  .agents/dashboard/status/*.md      one file per agent
  .agents/dashboard/blockers/*.md    one file per blocker
  .agents/dashboard/messages/*.md    one file per message
  .agents/PENDING_DOCS_RU.md
  .agents/UNAPPROVED_CHANGES_RU.md
  .agents/TEST_RUN_RU.md
  .agents/UX_FINDINGS_RU.md

The generated HTML is read-only output. Do not hand-edit it.
"""

from __future__ import annotations

import html
import re
import subprocess
import sys
from datetime import datetime
from pathlib import Path

try:
    import markdown as md
except Exception:  # pragma: no cover - fallback for a minimal Python
    md = None

ROOT = Path(__file__).resolve().parents[1]
AGENTS = ROOT / ".agents"
DASH = AGENTS / "dashboard"
OUT = DASH / "index.html"


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8") if path.is_file() else ""


def meta(text: str, key: str) -> str:
    pattern = re.compile(rf"^\*\*{re.escape(key)}:\*\*\s*(.+?)\s*$", re.MULTILINE)
    match = pattern.search(text)
    return match.group(1) if match else ""


def markdown(text: str) -> str:
    if md is not None:
        try:
            return md.markdown(
                text,
                extensions=["fenced_code", "tables", "sane_lists"],
                output_format="html5",
            )
        except Exception:
            pass
    return f"<pre>{html.escape(text)}</pre>"


def render_files(directory: Path) -> list[tuple[Path, str]]:
    if not directory.is_dir():
        return []
    return [
        (path, read(path))
        for path in sorted(directory.glob("*.md"))
        if path.name.lower() != "readme.md"
    ]


def git(args: list[str]) -> str:
    try:
        result = subprocess.run(
            ["git", "-C", str(ROOT), *args],
            capture_output=True,
            text=True,
            timeout=5,
            check=False,
        )
    except Exception:
        return ""
    return result.stdout.strip() if result.returncode == 0 else ""


def card(title: str, body: str, extra: str = "") -> str:
    return (
        f'<article class="card"><h3>{html.escape(title)}</h3>'
        f"{extra}<div class=\"md\">{body}</div></article>"
    )


def priority_key(item: tuple[Path, str]) -> tuple[int, str]:
    priority = meta(item[1], "Priority").upper()
    order = {"P0": 0, "P1": 1, "P2": 2, "P3": 3}
    return order.get(priority, 9), item[0].name


def main() -> int:
    blockers = sorted(render_files(DASH / "blockers"), key=priority_key)
    agents = render_files(DASH / "status")
    messages = list(reversed(render_files(DASH / "messages")))

    blocker_html = "".join(
        card(
            f"{meta(text, 'Priority') or '—'} · {path.stem}",
            markdown(text),
        )
        for path, text in blockers
    ) or "<p>No blockers recorded.</p>"

    agent_html = "".join(
        card(path.stem, markdown(text)) for path, text in agents
    ) or "<p>No agent status yet.</p>"

    message_items = []
    for path, text in messages:
        sender = meta(text, "From")
        receiver = meta(text, "To")
        route = (
            f"{html.escape(sender)} → {html.escape(receiver)}"
            if sender or receiver
            else path.stem
        )
        message_items.append(
            card(path.stem, markdown(text), f'<p class="meta">{route}</p>')
        )
    message_html = "".join(message_items) or "<p>No messages yet.</p>"

    pending = markdown(read(AGENTS / "PENDING_DOCS_RU.md")) or "<p>No pending docs file.</p>"
    unapproved = markdown(read(AGENTS / "UNAPPROVED_CHANGES_RU.md")) or "<p>No journal.</p>"
    tests = markdown(read(AGENTS / "TEST_RUN_RU.md")) or "<p>No test report.</p>"
    ux = markdown(read(AGENTS / "UX_FINDINGS_RU.md")) or "<p>No UX findings.</p>"

    head = git(["rev-parse", "--short", "HEAD"]) or "unknown"
    branch = git(["rev-parse", "--abbrev-ref", "HEAD"]) or "unknown"
    commits = git(["log", "-8", "--format=%h %ad %s", "--date=short"])
    commit_html = "<pre>" + html.escape(commits) + "</pre>" if commits else "<p>No git log.</p>"

    generated = datetime.now().strftime("%Y-%m-%d %H:%M:%S")
    page = f"""<!doctype html>
<html lang="ru">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Skadi Agent Dashboard</title>
<style>
:root {{ color-scheme: light dark; --bg:#f6f7f9; --panel:#ffffff; --ink:#202124; --muted:#68717a; --line:#d9dee4; --accent:#2f6f8f; }}
@media (prefers-color-scheme: dark) {{ :root {{ --bg:#15181c; --panel:#1f242a; --ink:#e7edf3; --muted:#a7b2be; --line:#39424d; --accent:#7cc4e8; }} }}
* {{ box-sizing: border-box; }}
body {{ margin:0; background:var(--bg); color:var(--ink); font:15px/1.55 system-ui,Segoe UI,sans-serif; }}
main {{ max-width:1180px; margin:0 auto; padding:28px 22px 60px; }}
header {{ border-bottom:2px solid var(--line); padding-bottom:18px; margin-bottom:22px; }}
h1 {{ margin:0 0 6px; font-size:28px; }}
h2 {{ margin:26px 0 10px; font-size:19px; }}
h3 {{ margin:0 0 8px; font-size:16px; }}
.sub {{ color:var(--muted); margin:0; }}
.meta {{ color:var(--muted); margin:-2px 0 8px; font-size:13px; }}
.grid {{ display:grid; grid-template-columns:repeat(auto-fit,minmax(300px,1fr)); gap:14px; }}
.card {{ background:var(--panel); border:1px solid var(--line); border-radius:10px; padding:14px 16px; margin:10px 0; }}
.md p:first-child {{ margin-top:0; }}
.md p:last-child {{ margin-bottom:0; }}
.md pre, pre {{ background:#11151a; color:#e6edf3; padding:12px; border-radius:8px; overflow:auto; }}
.md code {{ background:rgba(127,127,127,.15); padding:1px 4px; border-radius:4px; }}
.md pre code {{ background:none; padding:0; }}
.md ul {{ padding-left:20px; }}
details {{ background:var(--panel); border:1px solid var(--line); border-radius:10px; padding:10px 14px; margin:12px 0; }}
summary {{ cursor:pointer; font-weight:600; }}
a {{ color:var(--accent); }}
.small {{ color:var(--muted); font-size:12px; }}
</style>
</head>
<body>
<main>
<header>
<h1>Skadi Agent Dashboard</h1>
<p class="sub">Generated {html.escape(generated)} · branch <code>{html.escape(branch)}</code> · HEAD <code>{html.escape(head)}</code></p>
<p class="small">Source: <code>.agents/dashboard/</code>; generated read-only HTML. Do not edit index.html by hand.</p>
</header>

<h2>Blockers</h2>
<div class="grid">{blocker_html}</div>

<h2>Agents</h2>
<div class="grid">{agent_html}</div>

<h2>Messages</h2>
{message_html}

<h2>Release and handoff documents</h2>
<details open><summary>Pending documentation ({html.escape('PENDING_DOCS_RU.md')})</summary><div class="md">{pending}</div></details>
<details><summary>Unapproved changes ({html.escape('UNAPPROVED_CHANGES_RU.md')})</summary><div class="md">{unapproved}</div></details>
<details><summary>Verification ({html.escape('TEST_RUN_RU.md')})</summary><div class="md">{tests}</div></details>
<details><summary>UX findings ({html.escape('UX_FINDINGS_RU.md')})</summary><div class="md">{ux}</div></details>

<h2>Recent commits</h2>
{commit_html}

<p class="small">Rebuild: <code>python scripts/build_agent_dashboard.py</code> from <code>v01/</code>.</p>
</main>
</body>
</html>
"""
    OUT.write_text(page, encoding="utf-8")
    print(f"wrote {OUT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
