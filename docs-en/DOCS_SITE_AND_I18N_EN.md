# Docs Site and Localization

This page describes the current technical setup for the Skadi HTML documentation
site and the RU/EN documentation flow.

## Current source of truth

- Russian Markdown files in `docs/` are the primary source of truth.
- English source pages live in `docs-en/`.
- The user overview comes from `docs/SKADI_DOCS_USER_RU.md` and
  `docs-en/SKADI_DOCS_USER_EN.md`; edit those sources rather than generated pages
  or a second copy in Python.
- If an English page is missing, the docs-site sync step generates a placeholder
  page instead of pretending the page is fully translated.

## Site generation flow

The current stack is:

- `MkDocs`
- `Material for MkDocs`
- `mkdocs-static-i18n`

The docs site is generated from Markdown, not edited directly:

1. source files are read from `docs/` and `docs-en/`;
2. `scripts/sync_docs_site.py` assembles the docs tree into `.docs-build/`;
3. `mkdocs build` or `mkdocs serve` produces the final HTML output in `site/`.

`ROUTE_MAP` in the sync script maps source files to site URLs. Links using known
source filenames are rewritten to site routes, retaining fragments after `#`.
Navigation and translated section names live in `mkdocs.yml`. Add new documents
to both routes and navigation. The textbook is maintained separately.

## Verification

`.github/workflows/docs-site.yml` already checks consistency, syncs sources,
and runs a strict MkDocs build for documentation changes on push/pull request.
That workflow has no deployment job.

```sh
python scripts/check_docs_consistency.py
python scripts/sync_docs_site.py
python -m mkdocs build --strict
```

Use separate build/site directories during concurrent work to avoid replacing
someone else's preview.

## Translation policy

- Russian-first authoring is intentional.
- English pages are added incrementally where polished translations are useful.
- Machine translation can be used as a draft, but published English pages should
  be reviewed before they become a source page in `docs-en/`.

## Current practical scope

The first pages worth keeping translated are user-facing pages such as:

- getting started;
- CLI/TUI usage;
- showcase programs;
- selected docs-site workflow notes.

Internal drafts and contracts can continue to fall back to placeholders until
they need real English readers.
