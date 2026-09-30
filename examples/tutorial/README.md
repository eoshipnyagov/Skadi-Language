# Tutorial examples

These standalone files accompany the draft T04 and T05 lessons:
[RU](../../docs/tutorial/T04_FIRST_PROGRAM_RU.md) and
[EN](../../docs-en/tutorial/T04_FIRST_PROGRAM_EN.md).
They do not require a project manifest or Cargo.

From this directory, with Skadi installed:

```powershell
skadi-cli quick-run t04-hello.skd
skadi-cli quick-run t04-greeting.skd
skadi-cli quick-run t05-values.skd
skadi-cli quick-run t05-update.skd
```

The greeting example asks for a name. Type a response and press Enter.
The lessons also contain explicitly marked counterexamples; the two invalid
T05 programs are intentionally kept in the lesson text, not in this directory.

Check formatting:

```powershell
skadi-cli format --check t04-hello.skd t04-greeting.skd t05-values.skd t05-update.skd
```
