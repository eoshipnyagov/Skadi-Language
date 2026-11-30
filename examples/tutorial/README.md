# Tutorial examples

These standalone files accompany the draft T04–T14 lessons:
[RU learning path](../../docs/tutorial/README_RU.md) and
[EN learning path](../../docs-en/tutorial/README_EN.md).
They do not require a project manifest or Cargo.

From this directory, with Skadi installed:

The commands are the same in Windows PowerShell, macOS Terminal and Ubuntu.
Run one example at a time:

```sh
skadi quick-run t04-hello.skd
skadi quick-run t04-greeting.skd
skadi quick-run t05-values.skd
skadi quick-run t05-update.skd
skadi quick-run t06-text.skd
skadi quick-run t07-expressions.skd
skadi quick-run t07-precedence.skd
skadi quick-run t07-division.skd
skadi quick-run t08-conditions.skd
skadi quick-run t09-while.skd
skadi quick-run t10-lists.skd
skadi quick-run t11-iterate.skd
skadi quick-run t12-functions.skd
skadi quick-run t13-decomposition.skd
skadi quick-run t14-sort.skd
```

The greeting, text and decomposition examples ask for a name. Type a response
and press Enter. The sorting example asks for four words: try pear, a, banana,
ox, one per line. It prints a, ox, pear, banana after the prompts.
The lessons also contain explicitly marked counterexamples; the two invalid
T05 programs are intentionally kept in the lesson text, not in this directory.

## Optional Canvas Pilot

The T04 visual experiment is separate from the console path:

```sh
skadi quick-run t04-canvas-hello.skd
```

Currently requires Windows for the window presenter. It draws a greeting on
a dark background with two cyan lines. Close the window to finish; unlike
console examples, it stays running until then. macOS and Ubuntu users can
skip this optional experiment. The lesson treats the setup as a black box
and asks students to change only the text literal.

Check its formatting separately:

```sh
skadi format --check t04-canvas-hello.skd
```

## Formatting the Console Examples

```sh
skadi format --check t04-hello.skd t04-greeting.skd t05-values.skd t05-update.skd t06-text.skd t07-expressions.skd t07-precedence.skd t07-division.skd t08-conditions.skd t09-while.skd t10-lists.skd t11-iterate.skd t12-functions.skd t13-decomposition.skd t14-sort.skd
```
