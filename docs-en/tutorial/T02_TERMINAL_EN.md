# T02. Commands, Flags, Arguments and the Working Folder

**Draft for educational review. The topic's number and position can change.**

[Previous: T01](T01_ORIENTATION_EN.md) · [Tutorial path](README_EN.md)

**Lesson task:** open a terminal, create a lesson folder and learn to read
a command. You do not need Skadi yet.

<details markdown="1">
<summary>Lesson concepts and tags</summary>

**Introduced:** terminal, shell, command, flag, option, argument,
working directory and path.

**Deepened:** launching a program.

**Tags:** `#terminal #commands #paths`.

</details>

## 1. Open a Terminal

A terminal lets you control a computer with text commands.
A **shell** reads and executes them. This lesson uses PowerShell on Windows
and the system's usual terminal on macOS and Ubuntu.

| System | How to open it |
|---|---|
| Windows | Find PowerShell in the Start menu and open it |
| macOS | Find Terminal using Spotlight or the applications list |
| Ubuntu | Find Terminal in the application menu; Ctrl+Alt+T usually works |

Administrator privileges are not needed. Open a normal window.

Text before the cursor is the **shell prompt**. For example, PowerShell's
prompt can start with `PS` and end with `>`.
It is not a command: do not copy it from someone else's example.

**Workflow:** type a command → press Enter → inspect the result.
Run the commands below one at a time rather than pasting the whole lesson.

## 2. Find Your Current Folder

The shell has a **working directory**: its current folder.
When a command receives a short file or folder name, it usually looks there.

Run the command for your system:

| Windows / PowerShell | macOS / Ubuntu |
|---|---|
| `Get-Location` | `pwd` |

The result is a path to your current folder. It belongs to your computer
and need not match the author's. Windows paths commonly contain a drive letter
and `\`; macOS and Ubuntu paths use `/`.

Now list the folder's contents:

| Windows / PowerShell | macOS / Ubuntu |
|---|---|
| `Get-ChildItem -Name` | `ls` |

You will see file and folder names. No output can mean the folder is empty,
not that the command is broken.

**Check:** can you name the current folder and an item inside it?
If the output is empty, explaining why there are no names is enough.

## 3. Read a Command

A command can include a name, settings and supplied values:

```text
command name + options or flags + arguments
```

Not every part is required. For example, `pwd` works by itself.

An **argument** supplies a value: a folder name, path or other text.
A **flag** enables a behavior. The broader term **option** means a command
setting; some options accept a value of their own.

For an example, list your current folder like this:

| System | Command |
|---|---|
| Windows / PowerShell | `Get-ChildItem -Path . -Name` |
| macOS / Ubuntu | `ls -a .` |

| Part | PowerShell | macOS / Ubuntu |
|---|---|---|
| Command name | `Get-ChildItem` | `ls` |
| Settings | `-Path` accepts a path; `-Name` requests names | `-a` includes hidden names |
| Argument | `.` supplies the value for `-Path` | `.` names the folder to list |

`.` means the current folder. Settings differ between commands:
you cannot automatically add `-a` to every program.

You do not need to memorize all flags. Recognizing the parts is enough for now.

## 4. Create a Lesson Folder

If your current folder is writable, run:

```sh
mkdir skadi-lessons
```

This creates a folder and works on all three systems.

Creating a folder does **not** move the shell into it. To enter it, run:

```sh
cd skadi-lessons
```

Run `Get-Location` or `pwd` again.
The path should end with `skadi-lessons`.

**Visible result:** a folder was created and became the working directory.
`cd` may print nothing; verify the new path.

<details markdown="1">
<summary>If the folder exists already or cannot be created</summary>

Create it only once. If a repeated attempt reports that `skadi-lessons`
already exists, continue with `cd skadi-lessons`.

If creation is denied, choose one of your own writable folders.
Do not open an administrator terminal just for this exercise.
Use exactly the same name when creating and entering the folder.

</details>

## 5. Leave the Folder and Return

`..` means the parent folder: one level up.

```sh
cd ..
```

Inspect the path, then return:

```sh
cd skadi-lessons
```

Check your current folder again. You can now verify where commands operate,
not just type them.

## Counterexample: Right Name, Wrong Folder

While inside `skadi-lessons`, run `cd skadi-lessons` again.
Unless another folder of the same name exists inside it, the command fails:
the shell looks relative to the current folder, not across the whole computer.

Do not repeat the command randomly. Inspect your current path and contents.
You are already inside the correct folder; another move is unnecessary.

The same principle will help when you run a program file by name.

<details markdown="1">
<summary>A path containing spaces</summary>

If a folder is named `my lessons`, quote its name:

```sh
cd "my lessons"
```

This assumes the folder exists inside the current one.
Quotes help pass the entire path instead of separate words.
Our exercises use `skadi-lessons`, without spaces.

</details>

<details markdown="1">
<summary>Another Windows command: ipconfig</summary>

In PowerShell, `ipconfig` displays network connection information.
This demonstrates launching a separate system program from the same terminal.
For now, observe that it receives a command and prints a result;
network configuration is not part of this lesson.

</details>

## A Small Exercise

1. Name your working folder before and after moving.
2. Move to the parent folder and return.
3. Identify the command name and argument in `cd skadi-lessons`.
4. Identify an option or flag in the listing command.
5. Explain why an existing folder's name does not always let you enter it.

**Self-check:** identify your working folder, list its contents and move
to another folder without copying the shell prompt.

You can stop here. Closing the terminal does not delete the folder;
a new terminal may start somewhere else, so check again.

Environment setup comes next. T03 is currently being developed separately.
If Skadi is installed and ready, continue to [T04](T04_FIRST_PROGRAM_EN.md).
