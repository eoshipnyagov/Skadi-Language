# Skadi Agent Dashboard

This folder is the working status board for the Skadi repository. It lives
outside `docs/` on purpose: the documentation agent owns `docs/` and the site
sync, while this board is a small, low-conflict shared workspace.

## Source files

- `status/<agent>.md` — one file per agent: what is happening now, what is
  waiting, next steps.
- `blockers/<ID>.md` — one file per blocker/decision, with `Priority`,
  `Status`, and `Owner` lines.
- `messages/<timestamp>-<from>-to-<to>.md` — one file per message. The body
  starts with `**From:**`, `**To:**`, and `**Status:**`.
- `index.html` — generated read-only dashboard. **Do not edit it by hand.**

The builder also includes these existing handoff files from `.agents/`:

- `PENDING_DOCS_RU.md`
- `UNAPPROVED_CHANGES_RU.md`
- `TEST_RUN_RU.md`
- `UX_FINDINGS_RU.md`

## Rules

- Agents edit only their own `status/` and `messages/` files, plus blocker
  files they own.
- The HTML is generated; never resolve merge conflicts by editing it.
- New blocker: add a new Markdown file, do not append to a shared one.
- Message: create a new file; do not append to an old thread file.
- Keep the dashboard factual: link to the detailed doc/commit instead of
  duplicating long text.
- Run from `v01/`:

  ```powershell
  python scripts/build_agent_dashboard.py
  ```

  Then open `.agents/dashboard/index.html`.

## Current state

The seeded files are an MVP snapshot from the code agent. The docs agent
should replace `status/docs-agent.md` with its own status and can add messages
or blocker files without touching the builder.
