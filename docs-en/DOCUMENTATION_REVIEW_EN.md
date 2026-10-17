# Documentation Review and Follow-up Checks

Review date: 2026-10-09. Scope: site structure, source pages, and the latest
35 commits through `bd7bf3f` (2026-10-08). The working branch was
`docs/tutorial-draft`, with concurrent uncommitted changes. This review does
not certify compiler fixes. The textbook and its examples are outside its scope.

## Structural changes

- The user overview now comes from maintained RU/EN Markdown sources instead
  of a second copy embedded in the generator.
- Navigation follows getting started, tooling, language reference, platforms
  and integration, and practice. Existing page URLs are preserved.
- Numbers and units are separate from resources and execution. Canvas and
  Embedded are no longer grouped under future features.
- Six recent internal reports now have site routes and appear in the audit menu.
- The generator maps links using known source filenames to site routes and
  retains fragments. Historical report contents stay intact.
- The internal model section is named “Models and Design Directions” because
  it includes accepted and executable models as well as drafts.

The separately maintained textbook entry is explicitly exempt from this site's
route requirement; no textbook sources or examples were edited.

## Check after the concurrent bug fixes

Runtime descriptions and language contracts are deferred until the bug-fix
work settles. The main follow-up points are:

| Page or area | What to reconcile |
|---|---|
| Data model RU/EN, List | Old snapshot-retention wording versus heap slot ownership and region lifetime |
| Canvas RU/EN | The blanket ban on resource returns versus explicit `return move` factories |
| Data model RU/EN, Text/Path | Independent values, immutable contents, and explicit `view`/`edit` access |
| Internal documentation audit RU/EN | September baseline versus October ownership and cost checkpoints |
| Internal audit, error flow | Fail-soft indexed reads versus checked List writes |
| Quick references, migration, Memory, concurrency | Consistent value and snapshot terminology without promising universal complexity |

Switch this page to Russian for commit references and specific source filenames.
The [behavior registry](behavior-audit.en.md) and
[type-cost audit](type-cost-audit.en.md) provide the technical checkpoints.
Older reports describe their own dates, so later fixes should not rewrite their
historical results.

The package version remains `1.2.0-rc.4`. Distinguish changes in the working
tree, reviewed commits, and installed release archives. After the bug fixes,
review the final code and tests, update corresponding RU/EN pages together,
then run documentation consistency checks and a strict MkDocs build.

## Beginner-oriented editorial restructuring, 2026-10-09

Earlier findings describe pages before this pass. The user layer now follows
prerequisites and tasks:

- A complete first run: create hello.skd, create a project, replace main.skd,
  check, run, and verify program output.
- Installation links to that route; the CLI quick start is an everyday command
  reminder. Debugging, targets, and TUI controls stay in the tool reference.
- Basics cover declarations, literals, operators, and scope; advanced numeric
  rules and unfamiliar terms have separate numeric and glossary pages.
- Data has an overview plus Text/Path, Lists, Structs, and Labels/Tags pages.
- Memory focuses on regions, placement, and clearing. Advanced policies and
  recovery are separate; technical storage/checkpoint notes remain internal.
- Task lifecycle precedes channels; channels, stop/timeouts, interrupts, and
  platform details have dedicated pages.
- The user example catalog explains prerequisites and how to run an example;
  fixture and release smoke maintenance stays internal.

Eleven new user topics have real RU/EN sources. Existing page URLs are preserved;
this pass does not redefine the status of concurrent fixes or edit the textbook.

Validation: consistency (96 routes, 86 builtins), strict RU/EN site build, and
navigation checks. A separately built CLI passed 22 example/project checks.
The older local binary from 2026-10-06 failed the List copy example; the fresh
build passes it. No runtime sources were changed for that verification.
This validates selected examples, not the complete compiler test suite.

## User topic completeness, 2026-10-17

The preceding audit gaps are addressed with RU/EN pages for argument passing,
data access, Symbol/Char, UTF-8 bytes, and Path. Functions, Text APIs, when/is,
and short-circuit evaluation are expanded. Cross-task values and build status
are now in the menu; every user route has a navigation entry.

A fresh separate CLI build checked 27 positive/negative scenarios. Direct
constant List restrictions, bounded alias checks, and Path literal versus checked
I/O NUL rejection are explicit. No complete borrow checker is promised. These
checks cover selected examples, not the whole implementation test suite.
Implementation sources and textbook were not edited.

## Alignment with 80e3ea7, 2026-10-18

The publication set includes the new source pages, ROUTE_MAP, and MkDocs navigation.
Lists and advanced Memory belong to user documentation; cost, value-storage, and
fix reports belong to internal documentation. The tutorial is published separately
and is explicitly exempt from the shared route requirement. The consistency check
also detects duplicate routes, unknown navigation targets, and user pages missing
from navigation.

The guides cover readable List output without implicit copies, mutually exclusive
script and main modes, rejected explicit main calls, and the current Memory.reset()
name. The new skadi command describes source builds; the published archive has not
yet been updated. Implementation sources and the tutorial are outside this set.

Validated the isolated commit contents: 172 Markdown files, 144 routes,
103 builtins; strict RU/EN MkDocs build; 16 tests across entrypoint_contracts,
list_display, and memory_reset_contracts. Deliberately missing routes and menu
items are detected. Hashes of 55 tutorial and tutorial-example files are unchanged.
