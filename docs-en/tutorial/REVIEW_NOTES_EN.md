# Tutorial: Technical Review Notes

This is an author checklist, not a step in the learning path.
[Return to the path](README_EN.md).

## Before Publication

- T03 is deferred: installer and C compiler setup are being discussed separately.
  Do not promise complete automatic setup before verifying the distribution.
- Test T04–T14 on macOS and Ubuntu. Examples have only been executed
  on Windows with GCC; instructions cover all three platforms.
  Available WSL could not start because virtualization was disabled.
- Fix the intermittent text swap failure in T14 and repeat verification.
  Keep `list[index] = value`: this is the agreed API, not a reason to
  replace the teaching algorithm with a workaround.
- After educational review, include the tutorial in site generation and navigation.
  These pages are currently standalone drafts, not a published reference section.

## Reproduce the T14 Regression

Run `examples/tutorial/t14-sort.skd` and enter four lines:

```text
cat
dog
a
ox
```

Expected result: a, ox, cat, dog. Verification observed a, a, ox, cat
and a, ox, ox, cat despite successful process termination. Repeated testing
produced one incorrect run out of 12; individual runs can pass.
Check preservation of values during text swaps, not just the exit code.
The cause is not established; suspected text lifetime/copying issues
are not a confirmed diagnosis.

After fixing it, also test sorted and reversed input, equal lengths,
an empty line and `count = 0`.

## Verified

- 15 standalone lesson files build and run through `quick-run`;
  all pass `format --check`.
- 38 Skadi blocks in RU/EN pass formatting checks; valid ones run,
  and intentional T05 errors produce SC-SEM-020 and SC-SEM-010.
- T13's out-of-function `output(result)` counterexample produces SC-SEM-012.
- T12's print-instead-of-return counterexample does **not** fail validation:
  the current ordinary function returns a fallback 0 in this Int example.
  The lesson describes observed behavior without claiming all-path return checking.
- Local links, matching RU/EN code and tags, and HTML rendering of expandable
  blocks containing tables and code have been checked. `md_in_html` is enabled.

These checks do not mean the T14 regression is closed or that a full
cross-platform acceptance run has taken place.

