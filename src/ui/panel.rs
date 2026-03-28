use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use crate::app::{App, PanelTab};

pub fn draw(f: &mut Frame, app: &App, area: Rect) {
    if area.height == 0 || area.width == 0 {
        return;
    }

    let theme = &app.config.theme;
    let titles = vec![
        Span::styled(
            " Build ",
            Style::default().fg(if app.ui.panel_tab == PanelTab::Build {
                theme.accent
            } else {
                theme.muted
            }),
        ),
        Span::styled("│", Style::default().fg(theme.muted)),
        Span::styled(
            " Terminal ",
            Style::default().fg(if app.ui.panel_tab == PanelTab::Terminal {
                theme.accent
            } else {
                theme.muted
            }),
        ),
        Span::styled("│", Style::default().fg(theme.muted)),
        Span::styled(
            " Problems ",
            Style::default().fg(if app.ui.panel_tab == PanelTab::Problems {
                theme.accent
            } else {
                theme.muted
            }),
        ),
    ];

    let content_owned;
    let content: &str = match app.ui.panel_tab {
        PanelTab::Build => app.jobs.build_output.as_str(),
        PanelTab::Terminal => "No embedded terminal yet.",
        PanelTab::Problems => {
            if app.jobs.problems.is_empty() {
                "No problems found."
            } else {
                content_owned = app
                    .jobs
                    .problems
                    .iter()
                    .map(|diagnostic| {
                        format!(
                            "{}:{} - {}",
                            diagnostic.line + 1,
                            diagnostic.col + 1,
                            diagnostic.message
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                &content_owned
            }
        }
    };

    let mut lines: Vec<Line> = vec![Line::from(titles)];
    for content_line in content.lines() {
        let style = if content_line.contains("ERROR") || content_line.contains("error:") {
            Style::default().fg(theme.error)
        } else if content_line.contains("WARN") || content_line.contains("warning:") {
            Style::default().fg(theme.warning)
        } else if content_line.contains("BUILD SUCCESS") {
            Style::default()
                .fg(theme.success)
                .add_modifier(Modifier::BOLD)
        } else if content_line.contains("BUILD FAILURE") {
            Style::default()
                .fg(theme.error)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.text)
        };
        lines.push(Line::from(Span::styled(content_line.to_string(), style)));
    }

    let block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(theme.muted));

    f.render_widget(Paragraph::new(lines).block(block), area);
}
