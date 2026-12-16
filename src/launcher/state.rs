use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::models::{Environment, EnvironmentStatus};

pub const ACTIONS: [&str; 5] = ["enter", "start", "stop", "details", "start, stop others"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    List,
    Actions { name: String, cursor: usize },
    Details { name: String, scroll: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Continue,
    Quit,
    Enter(String),
    Start(String),
    Stop(String),
    Solo(String),
}

pub struct LauncherState {
    pub boxes: Vec<Environment>,
    pub filter: String,
    pub filtering: bool,
    pub cursor: usize,
    pub screen: Screen,
    pub notice: Option<String>,
    pub fatal: Option<String>,
}

impl LauncherState {
    pub fn new(boxes: Vec<Environment>) -> Self {
        Self {
            boxes,
            filter: String::new(),
            filtering: false,
            cursor: 0,
            screen: Screen::List,
            notice: None,
            fatal: None,
        }
    }

    pub fn fatal(message: String) -> Self {
        let mut state = Self::new(Vec::new());
        state.fatal = Some(message);
        state
    }

    pub fn visible(&self) -> Vec<usize> {
        let needle = self.filter.to_ascii_lowercase();
        self.boxes
            .iter()
            .enumerate()
            .filter(|(_, env)| env.status != EnvironmentStatus::Absent)
            .filter(|(_, env)| {
                if needle.is_empty() {
                    return true;
                }
                let secondary = crate::models::secondary_label(env).to_ascii_lowercase();
                env.name.to_ascii_lowercase().contains(&needle) || secondary.contains(&needle)
            })
            .map(|(index, _)| index)
            .collect()
    }

    pub fn selected_name(&self) -> Option<String> {
        self.visible()
            .get(self.cursor)
            .map(|index| self.boxes[*index].name.clone())
    }

    pub fn select_name(&mut self, name: Option<&str>) {
        if let Some(name) = name
            && let Some(pos) = self
                .visible()
                .iter()
                .position(|index| self.boxes[*index].name == name)
        {
            self.cursor = pos;
            return;
        }
        self.clamp_cursor();
    }

    pub fn clamp_cursor(&mut self) {
        let len = self.visible().len();
        if len == 0 {
            self.cursor = 0;
        } else if self.cursor >= len {
            self.cursor = len - 1;
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Step {
        if key.kind == KeyEventKind::Release {
            return Step::Continue;
        }
        if self.fatal.is_some() {
            return if quit_key(&key) || key.code == KeyCode::Esc {
                Step::Quit
            } else {
                Step::Continue
            };
        }
        self.notice = None;
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Step::Quit;
        }
        let screen = self.screen.clone();
        match screen {
            Screen::List => self.handle_list(key),
            Screen::Actions { .. } => self.handle_actions(key),
            Screen::Details { .. } => self.handle_details(key),
        }
    }

    fn handle_list(&mut self, key: KeyEvent) -> Step {
        if key.code == KeyCode::Esc {
            if self.filtering || !self.filter.is_empty() {
                self.filter.clear();
                self.filtering = false;
                self.cursor = 0;
                return Step::Continue;
            }
            return Step::Quit;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            return match key.code {
                KeyCode::Char('n') | KeyCode::Char('j') => {
                    self.move_cursor(1);
                    Step::Continue
                }
                KeyCode::Char('p') | KeyCode::Char('k') => {
                    self.move_cursor(-1);
                    Step::Continue
                }
                KeyCode::Char('u') => {
                    self.filter.clear();
                    self.filtering = false;
                    self.cursor = 0;
                    Step::Continue
                }
                _ => Step::Continue,
            };
        }
        if key.modifiers.contains(KeyModifiers::ALT) {
            return Step::Continue;
        }
        match key.code {
            KeyCode::Up => {
                self.move_cursor(-1);
                Step::Continue
            }
            KeyCode::Down => {
                self.move_cursor(1);
                Step::Continue
            }
            KeyCode::Enter => self.toggle_selected(),
            KeyCode::Right => self.open_actions(),
            KeyCode::Backspace => {
                pop_char(&mut self.filter);
                self.cursor = 0;
                Step::Continue
            }
            KeyCode::Char('/') if !self.filtering => {
                self.filtering = true;
                Step::Continue
            }
            KeyCode::Char(c @ ('j' | 'k')) if !self.filtering && self.filter.is_empty() => {
                self.move_cursor(if c == 'j' { 1 } else { -1 });
                Step::Continue
            }
            KeyCode::Char('q') if !self.filtering => Step::Quit,
            KeyCode::Char(c) => {
                self.filter.push(c);
                self.filtering = true;
                self.cursor = 0;
                Step::Continue
            }
            _ => Step::Continue,
        }
    }

    fn handle_actions(&mut self, key: KeyEvent) -> Step {
        if key.code == KeyCode::Esc || key.code == KeyCode::Left {
            self.screen = Screen::List;
            return Step::Continue;
        }
        if key.code == KeyCode::Char('q') && key.modifiers.is_empty() {
            return Step::Quit;
        }
        let cursor = match &self.screen {
            Screen::Actions { cursor, .. } => *cursor,
            _ => return Step::Continue,
        };
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                self.set_action_cursor(cursor.saturating_sub(1));
                Step::Continue
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.set_action_cursor((cursor + 1).min(ACTIONS.len() - 1));
                Step::Continue
            }
            KeyCode::Enter => self.run_action(cursor),
            KeyCode::Char(c @ '1'..='5') => self.run_action((c as u8 - b'1') as usize),
            _ => Step::Continue,
        }
    }

    fn handle_details(&mut self, key: KeyEvent) -> Step {
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                self.scroll_details(-1);
                Step::Continue
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.scroll_details(1);
                Step::Continue
            }
            KeyCode::Esc | KeyCode::Left | KeyCode::Enter | KeyCode::Backspace => {
                self.screen = Screen::List;
                Step::Continue
            }
            KeyCode::Char('q') if key.modifiers.is_empty() => Step::Quit,
            _ => Step::Continue,
        }
    }

    fn toggle_selected(&mut self) -> Step {
        let Some(index) = self.visible().get(self.cursor).copied() else {
            return Step::Continue;
        };
        let env = &self.boxes[index];
        let name = env.name.clone();
        if env.status == EnvironmentStatus::Running {
            Step::Stop(name)
        } else {
            Step::Start(name)
        }
    }

    fn scroll_details(&mut self, delta: i32) {
        if let Screen::Details { scroll, .. } = &mut self.screen {
            if delta < 0 {
                *scroll = scroll.saturating_sub(1);
            } else {
                *scroll = scroll.saturating_add(1);
            }
        }
    }

    fn open_actions(&mut self) -> Step {
        let Some(name) = self.selected_name() else {
            return Step::Continue;
        };
        self.screen = Screen::Actions { name, cursor: 0 };
        Step::Continue
    }

    fn set_action_cursor(&mut self, cursor: usize) {
        if let Screen::Actions { cursor: slot, .. } = &mut self.screen {
            *slot = cursor;
        }
    }

    fn run_action(&mut self, index: usize) -> Step {
        let Screen::Actions { name, .. } = &self.screen else {
            return Step::Continue;
        };
        let name = name.clone();
        match index {
            0 => Step::Enter(name),
            1 => Step::Start(name),
            2 => Step::Stop(name),
            3 => {
                self.screen = Screen::Details { name, scroll: 0 };
                Step::Continue
            }
            4 => Step::Solo(name),
            _ => Step::Continue,
        }
    }

    fn move_cursor(&mut self, delta: i32) {
        let len = self.visible().len();
        if len == 0 {
            self.cursor = 0;
            return;
        }
        if delta < 0 {
            self.cursor = self.cursor.saturating_sub(1);
        } else if self.cursor + 1 < len {
            self.cursor += 1;
        }
    }
}

fn quit_key(key: &KeyEvent) -> bool {
    (key.code == KeyCode::Char('q') && key.modifiers.is_empty())
        || (key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL))
}

fn pop_char(text: &mut String) {
    let mut chars: Vec<char> = text.chars().collect();
    chars.pop();
    *text = chars.into_iter().collect();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::empty())
    }

    fn sample() -> LauncherState {
        LauncherState::new(vec![
            Environment {
                name: "caltui".to_string(),
                description: Some("notes".to_string()),
                status: EnvironmentStatus::Stopped,
                raw_status: "Created".to_string(),
                image: None,
                home: None,
                configured: false,
                id: None,
            },
            Environment {
                name: "habitat".to_string(),
                description: Some("rust box".to_string()),
                status: EnvironmentStatus::Running,
                raw_status: "Up".to_string(),
                image: None,
                home: None,
                configured: true,
                id: None,
            },
            Environment {
                name: "rust-dev".to_string(),
                description: None,
                status: EnvironmentStatus::Absent,
                raw_status: "not created".to_string(),
                image: None,
                home: None,
                configured: true,
                id: None,
            },
        ])
    }

    #[test]
    fn esc_cancels_without_a_selection() {
        let mut state = sample();
        assert_eq!(state.handle_key(key(KeyCode::Esc)), Step::Quit);
        assert_eq!(state.visible().len(), 2);
    }

    #[test]
    fn filter_uses_names_and_hides_absent_boxes() {
        let mut state = sample();
        state.handle_key(key(KeyCode::Char('h')));
        assert_eq!(state.selected_name().as_deref(), Some("habitat"));
        state.handle_key(key(KeyCode::Char('a')));
        assert_eq!(state.filter, "ha");
        state.handle_key(key(KeyCode::Esc));
        assert!(state.filter.is_empty());
        assert_eq!(state.handle_key(key(KeyCode::Esc)), Step::Quit);
    }

    #[test]
    fn slash_lets_a_filter_start_with_j() {
        let mut state = sample();
        state.handle_key(key(KeyCode::Char('j')));
        assert_eq!(state.selected_name().as_deref(), Some("habitat"));
        assert!(state.filter.is_empty());
        state.handle_key(key(KeyCode::Char('/')));
        state.handle_key(key(KeyCode::Char('j')));
        assert_eq!(state.filter, "j");
        assert!(state.selected_name().is_none());
    }

    #[test]
    fn action_menu_returns_the_box_name() {
        let mut state = sample();
        state.handle_key(key(KeyCode::Char('j')));
        assert_eq!(
            state.handle_key(key(KeyCode::Enter)),
            Step::Stop("habitat".to_string())
        );
        assert_eq!(state.handle_key(key(KeyCode::Right)), Step::Continue);
        assert!(matches!(state.screen, Screen::Actions { .. }));
        state.handle_key(key(KeyCode::Left));
        assert!(matches!(state.screen, Screen::List));
        state.handle_key(key(KeyCode::Right));
        assert_eq!(
            state.handle_key(key(KeyCode::Char('1'))),
            Step::Enter("habitat".to_string())
        );
        state.handle_key(key(KeyCode::Right));
        assert_eq!(
            state.handle_key(key(KeyCode::Char('5'))),
            Step::Solo("habitat".to_string())
        );
    }

    #[test]
    fn c_filters_instead_of_opening_options() {
        let mut state = sample();
        state.handle_key(key(KeyCode::Char('c')));
        assert_eq!(state.filter, "c");
        assert!(matches!(state.screen, Screen::List));
    }

    #[test]
    fn enter_starts_a_stopped_box() {
        let mut state = sample();
        assert_eq!(
            state.handle_key(key(KeyCode::Enter)),
            Step::Start("caltui".to_string())
        );
    }

    #[test]
    fn details_and_quit_do_not_run_a_command() {
        let mut state = sample();
        state.handle_key(key(KeyCode::Right));
        state.handle_key(key(KeyCode::Char('4')));
        assert!(matches!(state.screen, Screen::Details { .. }));
        assert_eq!(state.handle_key(key(KeyCode::Char('q'))), Step::Quit);
    }
}
