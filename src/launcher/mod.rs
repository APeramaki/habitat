mod state;
mod theme;
mod ui;
mod window;

use std::io::{self, IsTerminal, Stdout, Write};
use std::process::Command;
use std::time::Duration;

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::command::CommandRunner;
use crate::config::Config;
use crate::distrobox::{self, enter, start, start_and_stop_others, stop};
use crate::error::{Error, Result};
use crate::models::EnvironmentStatus;

use state::{LauncherState, Screen, Step};

pub fn run(runner: &impl CommandRunner, config: &Config) -> Result<()> {
    if theme::needs_window(io::stdin().is_terminal(), io::stdout().is_terminal()) {
        let rows = match distrobox::inventory(runner, config) {
            Ok(boxes) => theme::window_rows(live_count(&boxes)),
            Err(_) => theme::window_rows(1),
        };
        let code = spawn_foot(theme::WINDOW_COLS, rows)?;
        std::process::exit(code);
    }

    let mut state = match distrobox::inventory(runner, config) {
        Ok(boxes) => LauncherState::new(boxes),
        Err(err) => LauncherState::fatal(err.to_string()),
    };
    let mut ui = Ui::enter()?;
    let mut list_window = None;
    loop {
        ui.draw(&state)?;
        if !event::poll(Duration::from_millis(250))? {
            continue;
        }
        let Ok(event) = event::read() else {
            break;
        };
        let Event::Key(key) = event else {
            continue;
        };
        if key.kind == KeyEventKind::Release {
            continue;
        }
        let previous = state.screen.clone();
        match state.handle_key(key) {
            Step::Continue => {}
            Step::Quit => break,
            Step::Enter(name) => {
                drop(ui);
                return enter(runner, config, &name);
            }
            Step::Start(name) => {
                show_notice(&mut ui, &mut state, &format!("starting {name}"))?;
                apply(&mut state, runner, config, start(runner, config, &name));
            }
            Step::Stop(name) => {
                show_notice(&mut ui, &mut state, &format!("stopping {name}"))?;
                apply(&mut state, runner, config, stop(runner, config, &name));
            }
            Step::Solo(name) => {
                show_notice(
                    &mut ui,
                    &mut state,
                    &format!("starting {name}, stopping others"),
                )?;
                apply(
                    &mut state,
                    runner,
                    config,
                    start_and_stop_others(runner, config, &name),
                );
            }
        }
        fit_window(&ui, &state, &previous, &mut list_window);
    }
    Ok(())
}

fn fit_window(
    ui: &Ui,
    state: &LauncherState,
    previous: &Screen,
    list_window: &mut Option<window::ListWindow>,
) {
    let now = matches!(state.screen, Screen::Details { .. });
    let was = matches!(previous, Screen::Details { .. });
    if now == was {
        return;
    }
    let Ok(size) = ui.size() else {
        return;
    };
    if now {
        let Screen::Details { name, .. } = &state.screen else {
            return;
        };
        let rows = ui::detail_window_rows(&ui::detail_lines(state, name), size.width);
        window::grow_from_list(list_window, size.height, rows);
    } else if let Some(saved) = *list_window {
        window::restore(saved);
    }
}

fn apply(
    state: &mut LauncherState,
    runner: &impl CommandRunner,
    config: &Config,
    result: Result<String>,
) {
    let keep = state.selected_name();
    state.screen = Screen::List;
    match result {
        Ok(message) => match distrobox::inventory(runner, config) {
            Ok(boxes) => {
                state.boxes = boxes;
                state.select_name(keep.as_deref());
                state.notice = Some(message);
            }
            Err(err) => state.notice = Some(format!("{message}; refresh failed: {err}")),
        },
        Err(err) => {
            state.notice = Some(err.to_string());
            if let Ok(boxes) = distrobox::inventory(runner, config) {
                state.boxes = boxes;
                state.select_name(keep.as_deref());
            }
        }
    }
}

fn show_notice(ui: &mut Ui, state: &mut LauncherState, notice: &str) -> Result<()> {
    state.screen = Screen::List;
    state.notice = Some(notice.to_string());
    ui.draw(state)
}

fn live_count(boxes: &[crate::models::Environment]) -> usize {
    boxes
        .iter()
        .filter(|env| env.status != EnvironmentStatus::Absent)
        .count()
}

fn spawn_foot(cols: u16, rows: u16) -> Result<i32> {
    let exe = std::env::current_exe()?;
    let status = Command::new("foot")
        .args(theme::foot_args(&exe, cols, rows))
        .status()
        .map_err(|source| {
            if source.kind() == io::ErrorKind::NotFound {
                Error::FootMissing
            } else {
                Error::Spawn {
                    program: "foot".to_string(),
                    source,
                }
            }
        })?;
    Ok(status.code().unwrap_or(1))
}

struct Ui {
    terminal: Terminal<CrosstermBackend<Stdout>>,
}

impl Ui {
    fn enter() -> Result<Self> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen, crossterm::cursor::Hide)?;
        let terminal = Terminal::new(CrosstermBackend::new(stdout))?;
        Ok(Self { terminal })
    }

    fn draw(&mut self, state: &LauncherState) -> Result<()> {
        self.terminal.draw(|frame| ui::draw(frame, state))?;
        Ok(())
    }

    fn size(&self) -> Result<ratatui::layout::Size> {
        Ok(self.terminal.size()?)
    }
}

impl Drop for Ui {
    fn drop(&mut self) {
        restore_terminal();
    }
}

fn restore_terminal() {
    let _ = disable_raw_mode();
    let _ = execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
    let _ = io::stdout().flush();
}
