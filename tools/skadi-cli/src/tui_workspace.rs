use super::*;
use ratatui::widgets::Padding;

fn panel(title: &str) -> Block<'_> {
    Block::default()
        .borders(Borders::ALL)
        .padding(Padding::horizontal(1))
        .title(title)
}
pub(super) fn next_step(app: &App) -> (char, &'static str, &'static str) {
    if !app.project.summary.loaded {
        return (
            'n',
            "Create your first project",
            "A starter project contains Skadi.toml and src/main.skd. Use o to open an existing project.",
        );
    }
    if !app.project.entry_exists {
        return (
            'm',
            "Set up the entry file",
            "Check the entry path in Config. Press g there to generate a missing starter file.",
        );
    }
    if let Some(last) = &app.last_action {
        if !last.ok {
            return if last.source == Some(FailureSource::Toolchain) {
                (
                    'd',
                    "Check your C toolchain",
                    "Checking source needs no C compiler. Build and run need a compiler for the selected target.",
                )
            } else {
                (
                    'e',
                    "Review the last failure",
                    "Diagnostics explains the result. Fix the source or configuration, then retry the action.",
                )
            };
        }
        if last.name == "check" {
            return (
                'r',
                "Run your program",
                "Build and execute the project. A C compiler is required. Use d for environment setup hints.",
            );
        }
        if last.name == "run" {
            return (
                'u',
                "Compare source and output",
                "Review the entry file, then edit in your preferred editor. Recheck after making changes.",
            );
        }
    }
    (
        'c',
        "Check your source",
        "Check syntax and types without a C compiler. Results describe the last check; recheck after editing source.",
    )
}

pub(super) fn render_home(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let rows = Layout::vertical([Constraint::Length(8), Constraint::Min(1)]).split(area);
    let (key, title, why) = next_step(app);
    let lines = vec![
        Line::from(Span::styled(title, tui_palette::accent())),
        Line::from(why),
        Line::from(""),
        Line::from(format!("Enter / {key}  Next step    :  Find an action")),
        Line::from("n new  o open  u source  a learn  v Git"),
    ];
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(panel(" Start here ").border_style(tui_palette::accent())),
        rows[0],
    );
    if area.width < 90 {
        let lines = vec![
            Line::from("Edit -> c check -> d environment -> r run"),
            Line::from("Check needs no C compiler; build/run require one."),
            Line::from(format!(
                "Git: {}",
                if app.git.branch.is_empty() {
                    app.git.message.clone()
                } else {
                    format!("{} | {}", app.git.branch, app.git.message)
                }
            )),
            Line::from("v Git details  F6 refresh  z project files"),
        ];
        frame.render_widget(
            Paragraph::new(lines)
                .wrap(Wrap { trim: false })
                .block(panel(" Workflow & Git ")),
            rows[1],
        );
        return;
    }
    let columns =
        Layout::horizontal([Constraint::Percentage(53), Constraint::Percentage(47)]).split(rows[1]);
    let mut workflow = vec![
        Line::from(Span::styled(
            "Your edit / check / run loop",
            tui_palette::accent(),
        )),
        Line::from("1. [u] Read the entry; edit in your editor."),
        Line::from("2. [c] Check syntax and types; [e] explains failures."),
        Line::from("3. [d] Inspect host and cross toolchain setup."),
        Line::from("4. [r] Build and run; read output in Build/Run."),
        Line::from("5. [l] Explore lifecycle facts after checking."),
        Line::from(""),
        Line::from(format!("Root: {}", app.project.summary.cwd.display())),
        Line::from("z manifest and build artifacts  a first-workflow guide"),
    ];
    if let Some(last) = &app.last_action {
        workflow.push(Line::from(format!(
            "Last {}: [{}] {}",
            last.name,
            if last.ok { "ok" } else { "failed" },
            last.summary
        )));
    }
    frame.render_widget(
        Paragraph::new(workflow)
            .wrap(Wrap { trim: false })
            .block(panel(" Workflow ")),
        columns[0],
    );
    let mut git = vec![
        Line::from(format!(
            "Branch: {}",
            if app.git.branch.is_empty() {
                "not available"
            } else {
                &app.git.branch
            }
        )),
        Line::from(app.git.message.clone()),
    ];
    if let Some(commit) = app.git.commits.first() {
        git.push(Line::from(format!("Last commit: {commit}")));
    }
    if let Some(upstream) = &app.git.upstream {
        git.push(Line::from(format!(
            "{upstream}: {} ahead, {} behind",
            app.git.ahead, app.git.behind
        )));
    }
    git.extend([
        Line::from(""),
        Line::from("A branch is your current line of work."),
        Line::from("A commit is a saved snapshot of changes."),
        Line::from("v details and changed files  F6 refresh"),
    ]);
    frame.render_widget(
        Paragraph::new(git)
            .wrap(Wrap { trim: false })
            .block(panel(" Git overview (read-only) ")),
        columns[1],
    );
}

pub(super) fn render_git(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let git = &app.git;
    let staged = git.changes.iter().filter(|c| c.staged()).count();
    let edited = git.changes.iter().filter(|c| c.unstaged()).count();
    let new = git.changes.iter().filter(|c| c.untracked()).count();
    let conflicts = git.changes.iter().filter(|c| c.conflict()).count();
    let mut lines = vec![Line::from(git.message.clone())];
    if let Some(root) = &git.root {
        lines.extend([
            Line::from(format!("Repository: {}", root.display())),
            Line::from(
                "Status covers the whole repository, including files outside this Skadi project.",
            ),
            Line::from(format!("Current branch: {}", git.branch)),
            Line::from(format!(
                "Staged: {staged}  Edited: {edited}  New: {new}  Conflicts: {conflicts}"
            )),
        ]);
        if let Some(upstream) = &git.upstream {
            lines.push(Line::from(format!(
                "Tracking {upstream}: {} ahead, {} behind (last local remote information)",
                git.ahead, git.behind
            )));
        } else {
            lines.push(Line::from(
                "No upstream branch configured; nothing is fetched automatically.",
            ));
        }
        lines.extend([
            Line::from(""),
            Line::from(Span::styled("Recent commits", tui_palette::accent())),
        ]);
        lines.extend(git.commits.iter().cloned().map(Line::from));
        if git.commits.is_empty() {
            lines.push(Line::from("No saved commits yet."));
        }
        lines.push(Line::from(format!(
            "Local branches: {}",
            git.branches.join(", ")
        )));
        lines.extend([
            Line::from(""),
            Line::from(Span::styled("Changed files", tui_palette::accent())),
        ]);
        for change in &git.changes {
            lines.push(Line::from(format!("[{}] {}", change.label(), change.path)));
        }
        if git.changes.is_empty() {
            lines.push(Line::from("Clean: files match the saved commit."));
        }
    }
    lines.extend([
        Line::from(""),
        Line::from(Span::styled("What these terms mean", tui_palette::accent())),
        Line::from("Branch: a named line of work. Commit: a saved snapshot in local history."),
        Line::from("STAGED: selected for the next commit. EDITED: changes not yet staged."),
        Line::from("NEW: Git does not track this file yet. CONFLICT: a merge needs attention."),
        Line::from("STAGED+EDITED: selected changes and newer edits both exist in the same file."),
        Line::from("Ahead/behind compares local commits with the last known upstream state."),
        Line::from("Git is optional. Skadi check/build/run work independently of Git."),
        Line::from("This screen never commits, switches branches, stages files or pushes."),
        Line::from("PgUp/PgDn scroll  Home top  F6 refresh"),
    ]);
    frame.render_widget(
        Paragraph::new(lines)
            .scroll((app.view_scroll, 0))
            .wrap(Wrap { trim: false })
            .block(panel(" Git ")),
        area,
    );
}

pub(super) fn load_source(app: &mut App) {
    app.source_content = app
        .project
        .summary
        .entry
        .as_ref()
        .ok_or_else(|| "Open a project to view its entry file.".to_string())
        .and_then(|path| {
            let size = fs::metadata(path)
                .map_err(|e| format!("Cannot read {}: {e}", path.display()))?
                .len();
            if size > 256 * 1024 {
                return Err("Entry is larger than 256 KiB. Open it in your editor.".into());
            }
            fs::read_to_string(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))
        });
}

pub(super) fn render_source(frame: &mut Frame<'_>, area: Rect, app: &App) {
    // Bounded reads avoid loading arbitrarily large source files into the renderer.
    let lines = match &app.source_content {
        Ok(source) => source
            .lines()
            .enumerate()
            .map(|(i, text)| Line::from(format!("{:>4} | {}", i + 1, text)))
            .collect::<Vec<_>>(),
        Err(message) => vec![
            Line::from(message.clone()),
            Line::from("Use o to open or n to create a project."),
        ],
    };
    let title = format!(
        " Source: {} | edit in your editor ",
        app.project
            .summary
            .entry
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "no entry".into())
    );
    frame.render_widget(
        Paragraph::new(lines)
            .scroll((app.view_scroll, 0))
            .wrap(Wrap { trim: false })
            .block(panel(&title)),
        area,
    );
}

pub(super) fn render_learn(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let steps = [
        (
            "1/3 Read the source",
            vec![
                "Skadi.toml configures your project and its entry file.",
                "The entry .skd contains the program; build/ holds generated artifacts.",
                "",
                "Example: output(\"Hello, Skadi!\")",
                "output writes a value to the console. Quotes mark text, not a variable name.",
                "",
                "Enter / u opens your actual entry file. Edit it in your preferred editor.",
            ],
        ),
        (
            "2/3 Check the program",
            vec![
                "skadi check checks syntax and types without a C compiler.",
                "It does not execute your program.",
                "",
                "If a check fails, Diagnostics shows the stage, code and location.",
                "Fix the source and repeat the check after editing.",
                "",
                "Enter / c checks your actual project. Use d for environment setup.",
            ],
        ),
        (
            "3/3 Build and run",
            vec![
                "skadi run builds your project and executes it.",
                "Skadi generates C, so a C compiler is needed for the selected target.",
                "",
                "Read stdout, stderr and exit status in Build/Run.",
                "For the example above, expected stdout is Hello, Skadi!",
                "",
                "Enter / r runs your actual project, not a demonstration.",
                "For programs needing input(), use skadi quick-run or skadi debug in the regular CLI.",
            ],
        ),
    ];
    let (title, body) = &steps[app.lesson];
    let mut lines = vec![
        Line::from(Span::styled(*title, tui_palette::accent())),
        Line::from(""),
    ];
    lines.extend(body.iter().map(|s| Line::from(*s)));
    lines.extend([
        Line::from(""),
        Line::from("Left/Right select button  Enter press  Up/Down tabs"),
    ]);
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(panel(" First workflow ")),
        area,
    );
}

pub(super) fn render_doctor_compact(frame: &mut Frame<'_>, area: Rect, app: &App) {
    let mut lines = vec![Line::from(format!(
        "Session: target={} cc={}",
        app.build_prefs.target,
        app.build_prefs.compiler.as_deref().unwrap_or("auto")
    ))];
    if let Some(report) = &app.environment.report {
        lines.push(Line::from(format!(
            "Host compiler: {}",
            if report.host_ready {
                "available"
            } else {
                "missing"
            }
        )));
        for compiler in &report.host_candidates {
            lines.push(Line::from(format!(
                "[{}] {}",
                if compiler.available { "ok" } else { "missing" },
                compiler.program
            )));
        }
        if !report.host_ready {
            lines.push(Line::from(report.host_install_hint.clone()));
        }
        lines.push(Line::from(""));
        for target in &report.targets {
            lines.push(Line::from(format!(
                "[{}] {}",
                if target.ready { "available" } else { "missing" },
                target.triple
            )));
            if target.triple == app.build_prefs.target && !target.ready {
                lines.push(Line::from(target.hint.clone()));
            }
        }
        lines.push(Line::from(
            "Build validates the selected target/compiler. Checking source needs neither.",
        ));
    } else {
        lines.extend([
            Line::from("d checks compiler availability and setup hints."),
            Line::from("Checking source needs no C compiler. Build and run require one."),
        ]);
    }
    frame.render_widget(
        Paragraph::new(lines)
            .scroll((app.view_scroll, 0))
            .wrap(Wrap { trim: false })
            .block(panel(" Environment ")),
        area,
    );
}
