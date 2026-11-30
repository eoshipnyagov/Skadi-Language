use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Region {
    Content,
    Actions,
}

impl App {
    pub(super) fn focus_region(&mut self, region: Region) {
        self.region = region;
        if region == Region::Actions {
            self.button_cursor = self.buttons.iter().position(|b| b.enabled).unwrap_or(0);
        }
    }
    pub(super) fn activate_focused_button(&mut self) -> Result<(), String> {
        let Some(hit) = self
            .buttons
            .get(self.button_cursor)
            .filter(|hit| hit.enabled)
        else {
            return Ok(());
        };
        let key = hit.key;
        let screen = self.screen;
        self.region = Region::Content;
        self.dispatch_button_key(key)?;
        if self.screen == screen
            && self.confirm_key.is_none()
            && !self.config.editing
            && self.bootstrap.mode == BootstrapMode::Idle
        {
            self.region = Region::Actions;
        }
        Ok(())
    }
    pub(super) fn dispatch_button_key(&mut self, key: KeyEvent) -> Result<(), String> {
        let previous = self.button_dispatch;
        self.button_dispatch = true;
        let result = self.handle_key(key);
        self.button_dispatch = previous;
        result
    }
    fn move_button(&mut self, forward: bool) {
        let enabled = self
            .buttons
            .iter()
            .enumerate()
            .filter_map(|(i, b)| b.enabled.then_some(i))
            .collect::<Vec<_>>();
        if enabled.is_empty() {
            return;
        }
        let current = enabled
            .iter()
            .position(|i| *i == self.button_cursor)
            .unwrap_or(0);
        self.button_cursor =
            enabled[(current + if forward { 1 } else { enabled.len() - 1 }) % enabled.len()];
    }
    pub(super) fn handle_region_key(&mut self, key: KeyEvent) -> Result<bool, String> {
        if self.button_dispatch {
            return Ok(false);
        }
        let modal = self.confirm_key.is_some();
        let input = (self.screen == AppScreen::Config && self.config.editing)
            || (self.screen == AppScreen::Bootstrap && self.bootstrap.mode != BootstrapMode::Idle);
        if modal || (input && self.region == Region::Actions) {
            match key.code {
                KeyCode::Left | KeyCode::Up | KeyCode::BackTab => self.move_button(false),
                KeyCode::Right | KeyCode::Down | KeyCode::Tab => self.move_button(true),
                KeyCode::Enter => self.activate_focused_button()?,
                KeyCode::Esc if !modal => self.region = Region::Content,
                _ => return Ok(false),
            }
            return Ok(true);
        }
        if input {
            if matches!(key.code, KeyCode::Tab | KeyCode::BackTab) {
                self.focus_region(Region::Actions);
                return Ok(true);
            }
            return Ok(false);
        }
        match key.code {
            KeyCode::Up | KeyCode::Down => {
                let screens = AppScreen::all();
                let index = screens.iter().position(|s| *s == self.screen).unwrap_or(0);
                let delta = if key.code == KeyCode::Down {
                    1
                } else {
                    screens.len() - 1
                };
                self.select_screen(screens[(index + delta) % screens.len()]);
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Tab | KeyCode::BackTab => {
                let forward = matches!(key.code, KeyCode::Right | KeyCode::Tab);
                if self.region != Region::Actions {
                    self.focus_region(Region::Actions);
                } else {
                    self.move_button(forward);
                }
            }
            KeyCode::Enter if self.region == Region::Actions => self.activate_focused_button()?,
            _ => return Ok(false),
        }
        Ok(true)
    }
}

pub(super) fn render_sections(frame: &mut Frame<'_>, area: Rect, app: &mut App) {
    let screens = AppScreen::all();
    let selected = screens.iter().position(|s| *s == app.screen).unwrap_or(0);
    let offset = selected.saturating_sub(area.height.saturating_sub(3) as usize);
    let items = screens
        .iter()
        .map(|s| ListItem::new(s.title()))
        .collect::<Vec<_>>();
    let mut state = ListState::default()
        .with_selected(Some(selected))
        .with_offset(offset);
    app.navigation = (offset..screens.len())
        .take(area.height.saturating_sub(2) as usize)
        .enumerate()
        .map(|(row, index)| {
            (
                Rect::new(
                    area.x + 1,
                    area.y + 1 + row as u16,
                    area.width.saturating_sub(2),
                    1,
                ),
                screens[index],
            )
        })
        .collect();
    frame.render_stateful_widget(
        List::new(items)
            .block(Block::default().borders(Borders::ALL).title(" Workspace "))
            .highlight_symbol("> ")
            .highlight_style(tui_palette::accent().add_modifier(Modifier::REVERSED)),
        area,
        &mut state,
    );
}
