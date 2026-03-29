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
    f.render_widget(
        Block::default().style(Style::default().bg(theme.surface_bg)),
        area,
    );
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
        Span::styled("│", Style::default().fg(theme.muted)),
        Span::styled(
            " Debug ",
            Style::default().fg(if app.ui.panel_tab == PanelTab::Debug {
                theme.accent
            } else {
                theme.muted
            }),
        ),
    ];

    let content_owned;
    let content: &str = match app.ui.panel_tab {
        PanelTab::Build => app.jobs.build_output.as_str(),
        PanelTab::Terminal => {
            content_owned = match app.terminal.status {
                crate::terminal::TerminalStatus::Idle => {
                    "Terminal idle. Select the tab to start a shell.".to_string()
                }
                crate::terminal::TerminalStatus::Starting => "Starting terminal...".to_string(),
                crate::terminal::TerminalStatus::Running => app.terminal.screen_text(),
                crate::terminal::TerminalStatus::Exited => format!(
                    "{}\n\n{}",
                    app.terminal.screen_text(),
                    app.terminal
                        .last_error
                        .clone()
                        .unwrap_or_else(|| "Terminal session ended.".to_string())
                ),
                crate::terminal::TerminalStatus::Error => app
                    .terminal
                    .last_error
                    .clone()
                    .unwrap_or_else(|| "Failed to start terminal.".to_string()),
            };
            &content_owned
        }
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
        PanelTab::Debug => {
            if !app.debug.active && app.debug.output.is_empty() {
                "No debug session active. Press Shift+F9 to start."
            } else {
                let status = match app.debug.status {
                    crate::debug::state::DebugStatus::Idle => "Idle",
                    crate::debug::state::DebugStatus::Starting => "Starting",
                    crate::debug::state::DebugStatus::Running => "Running",
                    crate::debug::state::DebugStatus::Stopped => "Stopped",
                    crate::debug::state::DebugStatus::Terminated => "Terminated",
                };
                let mut debug_text = format!("Status: {}\n", status);
                if !app.debug.stack_frames.is_empty() {
                    debug_text.push_str("\nStack Frames:\n");
                    for frame in &app.debug.stack_frames {
                        debug_text.push_str(&format!(
                            "  {} ({}:{})\n",
                            frame.name,
                            frame
                                .file
                                .as_ref()
                                .map(|f| f.display().to_string())
                                .unwrap_or_default(),
                            frame.line + 1
                        ));
                    }
                }
                if !app.debug.variables.is_empty() {
                    debug_text.push_str("\nVariables:\n");
                    for var in &app.debug.variables {
                        debug_text.push_str(&format!(
                            "  {} {} = {}\n",
                            var.var_type, var.name, var.value
                        ));
                    }
                }
                if !app.debug.output.is_empty() {
                    debug_text.push_str("\nOutput:\n");
                    debug_text.push_str(&app.debug.output);
                }
                content_owned = debug_text;
                &content_owned
            }
        }
    };

    let header_area = Rect {
        x: area.x,
        y: area.y.saturating_add(1),
        width: area.width,
        height: area.height.saturating_sub(1).min(1),
    };
    let content_area = Rect {
        x: area.x,
        y: area.y.saturating_add(2),
        width: area.width,
        height: area.height.saturating_sub(2),
    };
    let mut lines: Vec<Line> = Vec::new();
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
    if lines.is_empty() {
        lines.push(Line::from(""));
    }

    let block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(theme.muted));
    let scroll = match app.ui.panel_tab {
        PanelTab::Build => app.ui.build_scroll,
        PanelTab::Problems => app.ui.problems_scroll,
        PanelTab::Debug => app.ui.debug_scroll,
        PanelTab::Terminal => 0,
    };

    f.render_widget(block, area);
    if header_area.height > 0 {
        f.render_widget(Paragraph::new(vec![Line::from(titles)]), header_area);
    }
    if content_area.height > 0 {
        f.render_widget(Paragraph::new(lines).scroll((scroll, 0)), content_area);
    }
}
