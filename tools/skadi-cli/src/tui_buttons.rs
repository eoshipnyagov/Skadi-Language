//! Visible section actions, routed through the same keyboard handlers.
use super::*;
use ratatui::style::Color;

pub(super) struct Hit {
    pub area: Rect,
    pub key: KeyEvent,
    pub enabled: bool,
}

struct Button {
    label: String,
    key: KeyCode,
    primary: bool,
    enabled: bool,
}
impl Button {
    fn new(label: impl Into<String>, key: KeyCode) -> Self {
        Self {
            label: label.into(),
            key,
            primary: false,
            enabled: true,
        }
    }
    fn primary(mut self) -> Self {
        self.primary = true;
        self
    }
    fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

fn style(primary: bool, enabled: bool, color: bool) -> Style {
    let base = Style::default().add_modifier(Modifier::BOLD);
    if !color {
        return if enabled {
            base.add_modifier(Modifier::REVERSED)
        } else {
            base.add_modifier(Modifier::DIM)
        };
    }
    if !enabled {
        base.fg(Color::DarkGray)
    } else if primary {
        base.fg(Color::Black).bg(Color::Cyan)
    } else {
        base.fg(Color::White).bg(Color::Blue)
    }
}

fn controls(app: &App) -> Vec<Button> {
    let b = |label, key| Button::new(label, KeyCode::Char(key));
    let project = app.project.summary.loaded;
    if app.confirm_key.is_some() {
        return vec![
            b("s Save", 's').primary(),
            b("d Discard", 'd'),
            Button::new("Esc Cancel", KeyCode::Esc),
        ];
    }
    if app.pending.is_some() {
        return vec![
            Button::new("Esc Cancel operation", KeyCode::Esc).primary(),
            b("p Home", 'p'),
            b(": Actions", ':'),
        ];
    }
    if app.config.editing
        || (app.screen == AppScreen::Bootstrap && app.bootstrap.mode != BootstrapMode::Idle)
    {
        return vec![
            Button::new("Enter Confirm", KeyCode::Enter).primary(),
            Button::new("Esc Cancel", KeyCode::Esc),
        ];
    }
    let mut buttons = match app.screen {
        AppScreen::Home => vec![
            Button::new(
                format!("Enter {}", workspace::next_step(app).1),
                KeyCode::Enter,
            )
            .primary(),
            b("o Open", 'o'),
            b("n New", 'n'),
        ],
        AppScreen::Config => vec![
            Button::new("Enter Edit", KeyCode::Enter)
                .primary()
                .enabled(project),
            b("s Save", 's').enabled(project),
            b("g Create entry", 'g').enabled(project),
        ],
        AppScreen::Diagnostics => vec![
            b("c Check", 'c').primary().enabled(project),
            b("u Source", 'u'),
            b("p Home", 'p'),
        ],
        AppScreen::Lifecycle => vec![
            b("c Check", 'c').primary().enabled(project),
            b("1 All", '1'),
            b("2 Tasks", '2'),
            b("3 Channels", '3'),
            b("4 Memory", '4'),
            b("5 Resources", '5'),
        ],
        AppScreen::Debug => vec![
            Button::new(
                if app.debug.run_state == DebugRunState::Stopped {
                    "F5 Continue"
                } else {
                    "F5 Start"
                },
                KeyCode::F(5),
            )
            .primary()
            .enabled(project),
            Button::new("F10 Step", KeyCode::F(10))
                .enabled(app.debug.run_state == DebugRunState::Stopped),
            Button::new("F8 Stop", KeyCode::F(8)).enabled(app.debug.session.is_some()),
        ],
        AppScreen::BuildRun => vec![
            b("r Run", 'r').primary().enabled(project),
            b("b Build", 'b').enabled(project),
            b("d Environment", 'd'),
        ],
        AppScreen::Doctor => vec![
            b("d Check environment", 'd').primary(),
            b("m Config", 'm'),
            b("c Check source", 'c').enabled(project),
        ],
        AppScreen::Bootstrap => vec![
            b("n New project", 'n').primary(),
            b("o Open project", 'o'),
            b("i Init directory", 'i').enabled(!project),
        ],
        AppScreen::Source => vec![
            b("c Check", 'c').primary().enabled(project),
            b("r Run", 'r').enabled(project),
            Button::new("F6 Reload", KeyCode::F(6)),
        ],
        AppScreen::Learn => vec![
            Button::new("Previous step", KeyCode::Left).enabled(app.lesson > 0),
            Button::new("Enter Try step", KeyCode::Enter)
                .primary()
                .enabled(app.lesson == 0 || project),
            Button::new("Next step", KeyCode::Right).enabled(app.lesson < 2),
        ],
        AppScreen::Git => vec![
            Button::new("F6 Refresh", KeyCode::F(6)).primary(),
            b("p Home", 'p'),
            b("u Source", 'u'),
        ],
        AppScreen::Files => vec![
            b("m Config", 'm').primary(),
            b("b Build", 'b').enabled(project),
            b("p Home", 'p'),
        ],
        AppScreen::Help => vec![b("p Home", 'p').primary(), b("a Learn", 'a')],
    };
    buttons.push(b(": Actions", ':'));
    buttons
}

pub(super) fn render(frame: &mut Frame<'_>, area: Rect, app: &mut App) {
    let color = std::env::var_os("NO_COLOR").is_none();
    let mut x = area.x;
    let mut y = area.y;
    let mut rendered = Vec::new();
    for button in controls(app) {
        let text = format!(
            "  {}{} ",
            if button.enabled { "" } else { "[-] " },
            button.label
        );
        let width = Line::from(text.as_str()).width().min(u16::MAX as usize) as u16;
        if width > area.width {
            continue;
        }
        if x.saturating_add(width) > area.right() {
            x = area.x;
            y = y.saturating_add(1);
        }
        if y >= area.bottom() {
            break;
        }
        let area = Rect::new(x, y, width, 1);
        rendered.push((button, area, text));
        x = x.saturating_add(width + 1);
    }
    if !rendered
        .get(app.button_cursor)
        .is_some_and(|(b, _, _)| b.enabled)
    {
        app.button_cursor = rendered.iter().position(|(b, _, _)| b.enabled).unwrap_or(0);
    }
    for (index, (button, area, mut text)) in rendered.into_iter().enumerate() {
        let focused = app.region == Region::Actions && app.button_cursor == index && button.enabled;
        let mut button_style = style(button.primary, button.enabled, color);
        if focused {
            text.replace_range(..2, "> ");
            button_style = button_style.add_modifier(Modifier::UNDERLINED);
            if color {
                button_style = button_style.fg(Color::Black).bg(Color::Yellow);
            }
        }
        frame.render_widget(Paragraph::new(text).style(button_style), area);
        app.buttons.push(Hit {
            area,
            key: button.key.into(),
            enabled: button.enabled,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn buttons_have_background_and_monochrome_reverse_without_color() {
        assert_eq!(style(true, true, true).bg, Some(Color::Cyan));
        assert_eq!(style(false, true, true).bg, Some(Color::Blue));
        let mono = style(true, true, false);
        assert_eq!(mono.bg, None);
        assert!(mono.add_modifier.contains(Modifier::REVERSED));
        assert!(
            style(true, false, false)
                .add_modifier
                .contains(Modifier::DIM)
        );
    }
}
