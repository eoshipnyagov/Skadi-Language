# Reminder: Running Examples

Use this page when you forget the command or change operating systems.
Skadi must already be installed. T03 on installation is being prepared separately.

## One Route on All Platforms

1. Open the learning folder in your editor.
2. Save the example as `lesson.skd`.
3. Open a terminal in that folder.
4. Run `skadi quick-run lesson.skd`.

Each lesson uses its own filename. Use that name in the command.
A program using `input` waits for an answer and Enter.

<details markdown="1">
<summary>Windows: PowerShell</summary>

Check the working folder, list files, and run:

```powershell
Get-Location
Get-ChildItem -Name
skadi quick-run lesson.skd
```

Use `cd` first if the file is elsewhere. Quote paths containing spaces.
Enable file extensions in Explorer: `lesson.skd.txt` differs from `lesson.skd`.

</details>

<details markdown="1">
<summary>macOS: Terminal</summary>

```bash
pwd
ls
skadi quick-run lesson.skd
```

These commands also work in the default zsh. Keep the terminal open:
this is where the example prints its result.

</details>

<details markdown="1">
<summary>Ubuntu: Terminal</summary>

Open a terminal from the application menu or usually with Ctrl+Alt+T.

```bash
pwd
ls
skadi quick-run lesson.skd
```

Other Linux distributions use the same route once `skadi` is available.
Environment installation can differ.

</details>

## If It Does Not Start

Check whether the file is saved, its name matches the command, and you are in
the correct folder. A shell that cannot find `skadi` indicates a setup
issue rather than a Skadi source error.

Use Ctrl+C to interrupt a stuck console program. Running again starts afresh.

<details markdown="1">
<summary>Checking Formatting</summary>

```sh
skadi format --check lesson.skd
```

Formatting checks do not replace running and checking behavior.
Use `skadi format lesson.skd` to apply formatting.

</details>
