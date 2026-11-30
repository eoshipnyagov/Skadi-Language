use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Padding, Paragraph, Wrap},
};

pub struct Command {
    pub label: &'static str,
    pub key: char,
    pub description: &'static str,
    pub cli: &'static str,
}
pub const COMMANDS: &[Command] = &[
    Command {
        label: "Check source",
        key: 'c',
        description: "Check syntax and types. No C compiler needed; no files changed.",
        cli: "skadi check",
    },
    Command {
        label: "Build executable",
        key: 'b',
        description: "Translate Skadi to C, then compile for the session target. Requires a C toolchain.",
        cli: "skadi build [--target <target>] [--cc <compiler>]",
    },
    Command {
        label: "Run project",
        key: 'r',
        description: "Build and run. Output appears in Build/Run. For interactive input, use the CLI.",
        cli: "skadi run [--target <target>] [--cc <compiler>]",
    },
    Command {
        label: "Check environment",
        key: 'd',
        description: "Find host and cross toolchains and read installation hints.",
        cli: "skadi doctor",
    },
    Command {
        label: "Format source (changes files)",
        key: 'f',
        description: "Rewrite source files using the formatter. Use CLI format --check to inspect without rewriting.",
        cli: "skadi format",
    },
    Command {
        label: "Create project",
        key: 'n',
        description: "Enter a name to create a starter project under the selected directory.",
        cli: "skadi new <name>",
    },
    Command {
        label: "Open project",
        key: 'o',
        description: "Enter a directory path. Relative paths use the selected project root.",
        cli: "cd <project>; skadi tui",
    },
    Command {
        label: "Project overview",
        key: 'p',
        description: "Suggested next step, project context and Git summary.",
        cli: "skadi tui",
    },
    Command {
        label: "View source",
        key: 'u',
        description: "Read the entry file with line numbers. Edit source in your preferred editor.",
        cli: "Open the entry .skd in your editor",
    },
    Command {
        label: "Explore diagnostics",
        key: 'e',
        description: "Review errors, warnings and analysis facts. Left/Right selects a pane.",
        cli: "skadi check / skadi analyze",
    },
    Command {
        label: "Explore lifecycle",
        key: 'l',
        description: "Inspect Tasks, Channels, Memory and Resources after a check.",
        cli: "skadi analyze",
    },
    Command {
        label: "Debug workspace",
        key: 'x',
        description: "Inspect source positions, stack and locals. F5 starts/continues; F10 steps.",
        cli: "skadi debug",
    },
    Command {
        label: "Edit configuration",
        key: 'm',
        description: "Edit manifest or session build preferences. Press s in Config to save the manifest.",
        cli: "Edit Skadi.toml",
    },
    Command {
        label: "Git overview",
        key: 'v',
        description: "Read branches, recent commits and changed files. No Git changes are made.",
        cli: "git status / git log -5 / git branch",
    },
    Command {
        label: "Learn the first workflow",
        key: 'a',
        description: "Understand source, check, environment and run. No tutorial files are created automatically.",
        cli: "skadi check / skadi doctor / skadi run",
    },
    Command {
        label: "Keyboard help",
        key: 'h',
        description: "Navigation, shortcuts and current limitations.",
        cli: "skadi tui --help",
    },
];

pub fn accent() -> Style {
    let style = Style::default().add_modifier(Modifier::BOLD);
    if std::env::var_os("NO_COLOR").is_some() {
        style
    } else {
        style.fg(Color::Cyan)
    }
}

#[derive(Default)]
pub struct Palette {
    pub query: String,
    pub selected: usize,
    hits: Vec<(Rect, usize)>,
    execute_area: Option<Rect>,
}
pub enum Input {
    Stay,
    Close,
    Execute(char),
}
impl Palette {
    pub fn matches(&self) -> Vec<&'static Command> {
        let query = self.query.to_lowercase();
        COMMANDS
            .iter()
            .filter(|c| {
                format!("{} {} {}", c.label, c.description, c.cli)
                    .to_lowercase()
                    .contains(&query)
            })
            .collect()
    }
    pub fn key(&mut self, key: KeyEvent) -> Input {
        match key.code {
            KeyCode::Esc => return Input::Close,
            KeyCode::Enter => {
                if let Some(command) = self.matches().get(self.selected) {
                    return Input::Execute(command.key);
                }
            }
            KeyCode::Up => self.selected = self.selected.saturating_sub(1),
            KeyCode::Down => {
                self.selected = (self.selected + 1).min(self.matches().len().saturating_sub(1))
            }
            KeyCode::Backspace => {
                self.query.pop();
                self.selected = 0;
            }
            KeyCode::Char(ch)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                self.query.push(ch);
                self.selected = 0;
            }
            _ => {}
        }
        Input::Stay
    }
    pub fn render(&mut self, frame: &mut Frame<'_>) {
        let bounds = frame.area();
        let width = bounds.width.saturating_sub(2).min(90);
        let height = bounds.height.saturating_sub(2).min(26);
        let area = Rect::new(
            bounds.x + (bounds.width - width) / 2,
            bounds.y + (bounds.height - height) / 2,
            width,
            height,
        );
        let block = Block::default()
            .borders(Borders::ALL)
            .border_style(accent())
            .padding(Padding::horizontal(1))
            .title(" Find an action ");
        let inner = block.inner(area);
        frame.render_widget(Clear, area);
        frame.render_widget(block, area);
        let rows = Layout::vertical([
            Constraint::Length(2),
            Constraint::Min(1),
            Constraint::Length(7),
            Constraint::Length(1),
        ])
        .split(inner);
        frame.render_widget(Paragraph::new(format!("Search: {}_", self.query)), rows[0]);
        let commands = self.matches();
        let capacity = rows[1].height as usize;
        let offset = self.selected.saturating_sub(capacity.saturating_sub(1));
        self.hits = (offset..commands.len().min(offset + capacity))
            .enumerate()
            .map(|(row, index)| {
                (
                    Rect::new(rows[1].x, rows[1].y + row as u16, rows[1].width, 1),
                    index,
                )
            })
            .collect();
        self.execute_area = Some(rows[3]);

        let items = commands
            .iter()
            .map(|c| ListItem::new(format!("{} [{}]", c.label, c.key)))
            .collect::<Vec<_>>();
        let mut state = ListState::default().with_selected(if commands.is_empty() {
            None
        } else {
            Some(self.selected)
        });
        state = state.with_offset(offset);
        frame.render_stateful_widget(
            List::new(items)
                .highlight_symbol("> ")
                .highlight_style(accent()),
            rows[1],
            &mut state,
        );
        let detail = commands
            .get(self.selected)
            .map(|c| {
                vec![
                    Line::from(c.label),
                    Line::from(c.description),
                    Line::from(""),
                    Line::from(format!("CLI: {}", c.cli)),
                ]
            })
            .unwrap_or_else(|| vec![Line::from("No matching actions. Change your search.")]);
        frame.render_widget(Paragraph::new(detail).wrap(Wrap { trim: false }), rows[2]);
        frame.render_widget(
            Paragraph::new("Up/Down select  Enter execute  Esc close"),
            rows[3],
        );
    }
    pub fn click(&mut self, x: u16, y: u16) -> Input {
        let contains =
            |area: Rect| x >= area.x && x < area.right() && y >= area.y && y < area.bottom();
        if self.execute_area.is_some_and(contains) {
            return self.key(KeyCode::Enter.into());
        }
        if let Some((_, index)) = self.hits.iter().find(|(area, _)| contains(*area)) {
            self.selected = *index;
        }
        Input::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_and_shortcut_letters_do_not_execute_while_typing() {
        let mut p = Palette::default();
        for c in "doctor".chars() {
            assert!(matches!(p.key(KeyCode::Char(c).into()), Input::Stay));
        }
        assert_eq!(p.matches()[0].key, 'd');
        assert!(matches!(p.key(KeyCode::Enter.into()), Input::Execute('d')));
        p.query = "no-such-action".into();
        p.selected = 0;
        assert!(matches!(p.key(KeyCode::Enter.into()), Input::Stay));
    }

    #[test]
    fn mouse_selects_for_explanation_before_execution() {
        let mut p = Palette::default();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 24)).unwrap();
        terminal.draw(|f| p.render(f)).unwrap();
        let (area, index) = p.hits[2];
        assert!(matches!(p.click(area.x, area.y), Input::Stay));
        assert_eq!(p.selected, index);
        let execute = p.execute_area.unwrap();
        assert!(matches!(p.click(execute.x, execute.y), Input::Execute('r')));
    }
}
