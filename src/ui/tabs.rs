use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

use crate::app::App;

pub fn draw(f: &mut Frame, app: &App, area: Rect) {
    let theme = &app.config.theme;
    f.render_widget(
        Block::default().style(Style::default().bg(theme.surface_bg)),
        area,
    );

    if area.width == 0 || app.editor.buffers.is_empty() {
        f.render_widget(
            Paragraph::new(Line::from(vec![Span::styled(
                " No files open ",
                Style::default().fg(theme.muted),
            )])),
            area,
        );
        return;
    }

    let mut spans: Vec<Span> = Vec::new();
    for (index, buf) in app.editor.buffers.iter().enumerate() {
        let is_active = index == app.editor.active_buffer;
        let label = if buf.modified {
            format!(" {}* × ", buf.filename())
        } else {
            format!(" {} × ", buf.filename())
        };

        let style = if is_active {
            Style::default()
                .fg(theme.active_fg)
                .bg(theme.active_bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.muted).bg(theme.surface_bg)
        };
        spans.push(Span::styled(label, style));

        if index + 1 < app.editor.buffers.len() {
            spans.push(Span::styled("│", Style::default().fg(theme.muted)));
        }
    }

    f.render_widget(Paragraph::new(Line::from(spans)), area);
}
