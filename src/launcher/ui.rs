use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

use crate::models::{Environment, EnvironmentStatus};

use super::state::{ACTIONS, LauncherState, Screen};
use super::theme;

pub fn draw(frame: &mut Frame, state: &LauncherState) {
    let area = frame.area();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::HIGHLIGHT_HIGH))
        .style(Style::default().bg(theme::BASE).fg(theme::TEXT))
        .title(Span::styled(
            " habitat ",
            Style::default()
                .fg(theme::IRIS)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if let Some(message) = &state.fatal {
        frame.render_widget(
            Paragraph::new(message.clone())
                .style(Style::default().fg(theme::LOVE).bg(theme::BASE))
                .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .split(inner);

    match &state.screen {
        Screen::Details { name, scroll } => draw_details(frame, chunks[0], state, name, *scroll),
        _ => draw_list(frame, chunks[0], state),
    }
    frame.render_widget(prompt(state), chunks[1]);
    frame.render_widget(hint(state), chunks[2]);

    if let Screen::Actions { name, cursor } = &state.screen {
        draw_actions(frame, area, name, *cursor);
    }
}

fn draw_list(frame: &mut Frame, area: Rect, state: &LauncherState) {
    let visible = state.visible();
    if visible.is_empty() {
        let text = if state.filter.is_empty() {
            "no environments"
        } else {
            "no match"
        };
        let color = if state.filter.is_empty() {
            theme::MUTED
        } else {
            theme::GOLD
        };
        frame.render_widget(
            Paragraph::new(text).style(Style::default().fg(color).bg(theme::BASE)),
            area,
        );
        return;
    }
    let height = area.height as usize;
    let offset = if height == 0 || state.cursor < height {
        0
    } else {
        state.cursor + 1 - height
    };
    let width = area.width as usize;
    let lines: Vec<Line> = visible
        .iter()
        .enumerate()
        .skip(offset)
        .take(height)
        .map(|(row, index)| row_line(&state.boxes[*index], offset + row == state.cursor, width))
        .collect();
    frame.render_widget(Paragraph::new(lines), area);
}

fn row_line(env: &Environment, selected: bool, width: usize) -> Line<'static> {
    let bg = if selected {
        theme::HIGHLIGHT_MED
    } else {
        theme::BASE
    };
    let marker = if selected { ">" } else { " " };
    let marker_style = Style::default().fg(theme::GOLD).bg(bg);
    let glyph_style = Style::default().fg(status_color(env.status)).bg(bg);
    let name_style = Style::default()
        .fg(if selected { theme::IRIS } else { theme::TEXT })
        .bg(bg)
        .add_modifier(if selected {
            Modifier::BOLD
        } else {
            Modifier::empty()
        });
    let desc_style = Style::default().fg(theme::SUBTLE).bg(bg);
    let status_style = Style::default().fg(status_color(env.status)).bg(bg);
    let (name_width, desc_width) = columns(width);
    let name = pad(&env.name, name_width);
    let description = pad(&crate::models::secondary_label(env), desc_width);
    let status = pad(env.status.label(), 8);
    let glyph = env.status.glyph();
    let text = format!("{marker} {glyph} {name} {description} {status}");
    let used = text.chars().count();
    let mut spans = vec![
        Span::styled(marker.to_string(), marker_style),
        Span::styled(" ", Style::default().bg(bg)),
        Span::styled(env.status.glyph().to_string(), glyph_style),
        Span::styled(" ", Style::default().bg(bg)),
        Span::styled(name, name_style),
        Span::styled(" ", Style::default().bg(bg)),
        Span::styled(description, desc_style),
        Span::styled(" ", Style::default().bg(bg)),
        Span::styled(status, status_style),
    ];
    if width > used {
        spans.push(Span::styled(
            " ".repeat(width - used),
            Style::default().bg(bg),
        ));
    }
    Line::from(spans)
}

fn columns(width: usize) -> (usize, usize) {
    let fixed = 2 + 2 + 1 + 8 + 1;
    let rest = width.saturating_sub(fixed);
    let name = rest.min(16);
    let desc = rest.saturating_sub(name + 1);
    (name, desc)
}

pub(crate) fn detail_lines(state: &LauncherState, name: &str) -> Vec<String> {
    let Some(env) = state.boxes.iter().find(|env| env.name == name) else {
        return vec![format!("{name} is no longer available")];
    };
    vec![
        format!("status      {} {}", env.status.glyph(), env.status.label()),
        format!("image       {}", show(env.image.as_deref())),
        format!("home        {}", show(env.home.as_deref())),
        format!("configured  {}", if env.configured { "yes" } else { "no" }),
        format!("description {}", show(env.description.as_deref())),
        format!("id          {}", show(env.id.as_deref().map(short_id))),
    ]
}

pub(crate) fn detail_window_rows(lines: &[String], cols: u16) -> u16 {
    let width = cols.saturating_sub(2).max(1) as usize;
    let content = wrap_lines(lines, width).len() as u16;
    (content + 4).clamp(7, 24)
}

fn draw_details(frame: &mut Frame, area: Rect, state: &LauncherState, name: &str, scroll: usize) {
    let width = area.width as usize;
    let wrapped = wrap_lines(&detail_lines(state, name), width.max(1));
    let max_scroll = wrapped.len().saturating_sub(area.height as usize);
    let scroll = scroll.min(max_scroll);
    let lines: Vec<Line> = wrapped
        .into_iter()
        .skip(scroll)
        .take(area.height as usize)
        .map(|line| {
            Line::from(Span::styled(
                line,
                Style::default().fg(theme::TEXT).bg(theme::BASE),
            ))
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), area);
}

fn wrap_lines(lines: &[String], width: usize) -> Vec<String> {
    if width == 0 {
        return lines.to_vec();
    }
    let mut wrapped = Vec::new();
    for line in lines {
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            wrapped.push(String::new());
            continue;
        }
        for chunk in chars.chunks(width) {
            wrapped.push(chunk.iter().collect());
        }
    }
    wrapped
}

fn draw_actions(frame: &mut Frame, area: Rect, name: &str, cursor: usize) {
    let width = (name.chars().count() as u16 + 8).clamp(28, area.width.max(1));
    let height = (ACTIONS.len() as u16 + 2).min(area.height.max(1));
    let popup = centered(area, width, height);
    frame.render_widget(Clear, popup);
    let title = trunc(name, (width.saturating_sub(4)) as usize);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme::IRIS))
        .style(Style::default().bg(theme::OVERLAY).fg(theme::TEXT))
        .title(format!(" {title} "));
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    let visible = inner.height as usize;
    let offset = if visible == 0 || cursor < visible {
        0
    } else {
        cursor + 1 - visible
    };
    let lines: Vec<Line> = ACTIONS
        .iter()
        .enumerate()
        .skip(offset)
        .take(visible)
        .map(|(index, label)| {
            let selected = index == cursor;
            let marker = if selected { ">" } else { " " };
            let style = if selected {
                Style::default()
                    .fg(theme::IRIS)
                    .bg(theme::HIGHLIGHT_MED)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme::TEXT).bg(theme::OVERLAY)
            };
            Line::from(Span::styled(format!(" {marker} {label}"), style))
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

fn prompt(state: &LauncherState) -> Paragraph<'static> {
    let line = match &state.screen {
        Screen::Details { name, .. } => Line::from(Span::styled(
            trunc(name, 40),
            Style::default().fg(theme::IRIS).bg(theme::BASE),
        )),
        _ => Line::from(vec![
            Span::styled("> ", Style::default().fg(theme::LOVE).bg(theme::BASE)),
            Span::styled(
                state.filter.clone(),
                Style::default().fg(theme::TEXT).bg(theme::BASE),
            ),
            Span::styled("▌", Style::default().fg(theme::IRIS).bg(theme::BASE)),
        ]),
    };
    Paragraph::new(line)
}

fn hint(state: &LauncherState) -> Paragraph<'static> {
    let (text, color) = if let Some(notice) = &state.notice {
        (notice.clone(), theme::GOLD)
    } else {
        let text = match &state.screen {
            Screen::List => {
                let live = state
                    .boxes
                    .iter()
                    .filter(|env| env.status != EnvironmentStatus::Absent)
                    .count();
                let up = state
                    .boxes
                    .iter()
                    .filter(|env| env.status == EnvironmentStatus::Running)
                    .count();
                format!("{up}/{live}  enter start/stop  right options")
            }
            Screen::Actions { .. } => "enter run  1-5  left back".to_string(),
            Screen::Details { .. } => "up down  left back".to_string(),
        };
        (text, theme::MUTED)
    };
    Paragraph::new(text).style(Style::default().fg(color).bg(theme::BASE))
}

fn status_color(status: EnvironmentStatus) -> ratatui::style::Color {
    match status {
        EnvironmentStatus::Running => theme::FOAM,
        EnvironmentStatus::Stopped => theme::MUTED,
        EnvironmentStatus::Unknown => theme::GOLD,
        EnvironmentStatus::Absent => theme::MUTED,
    }
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect {
        x: area.x + area.width.saturating_sub(width) / 2,
        y: area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    }
}

fn pad(text: &str, width: usize) -> String {
    let cut = trunc(text, width);
    let extra = width.saturating_sub(cut.chars().count());
    format!("{cut}{}", " ".repeat(extra))
}

fn trunc(text: &str, width: usize) -> String {
    text.chars().take(width).collect()
}

fn show(text: Option<&str>) -> &str {
    match text {
        Some(text) if !text.is_empty() => text,
        _ => "-",
    }
}

fn short_id(id: &str) -> &str {
    id.get(..12).unwrap_or(id)
}
