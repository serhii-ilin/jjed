use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use crate::app::{App, FocusedPanel};

pub fn draw(f: &mut Frame, app: &App, area: Rect) {
    if area.width == 0 {
        return;
    }

    let theme = &app.config.theme;
    f.render_widget(
        Block::default().style(Style::default().bg(theme.surface_bg)),
        area,
    );
    let goals = &app.ui.goals;
    let visible_height = area.height as usize;
    let scroll = goals.scroll as usize;
    let mut lines: Vec<Line> = Vec::new();

    lines.push(Line::from(Span::styled(
        " Goals ",
        Style::default()
            .fg(theme.text)
            .add_modifier(Modifier::BOLD),
    )));

    if goals.goals.is_empty() {
        lines.push(Line::from(Span::styled(
            " No goals available",
            Style::default().fg(theme.muted),
        )));
    } else {
        let mut current_category = String::new();
        for (i, goal) in goals.goals.iter().enumerate().skip(scroll) {
            if lines.len() >= visible_height {
                break;
            }
            if goal.category != current_category {
                current_category = goal.category.clone();
                lines.push(Line::from(Span::styled(
                    format!(" [{}]", current_category),
                    Style::default()
                        .fg(theme.accent)
                        .add_modifier(Modifier::BOLD),
                )));
                if lines.len() >= visible_height {
                    break;
                }
            }

            let is_selected = i == goals.selected
                && app.ui.focused_panel == FocusedPanel::RightPanel;
            let style = if is_selected {
                Style::default().fg(theme.selected_fg).bg(theme.selected_bg)
            } else {
                Style::default().fg(theme.text)
            };
            let marker = if is_selected { ">" } else { " " };
            lines.push(Line::from(Span::styled(
                format!("{} {}", marker, goal.label),
                style,
            )));
        }
    }

    let border_style = if app.ui.focused_panel == FocusedPanel::RightPanel {
        Style::default().fg(theme.accent)
    } else {
        Style::default().fg(theme.muted)
    };

    let block = Block::default()
        .borders(Borders::LEFT)
        .border_style(border_style);
    f.render_widget(Paragraph::new(lines).block(block), area);
}
