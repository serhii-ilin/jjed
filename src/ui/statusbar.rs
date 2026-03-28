use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::{App, EditorMode};

pub fn draw(f: &mut Frame, app: &App, area: Rect) {
    let theme = &app.config.theme;

    let mode_str = match app.editor.mode {
        EditorMode::Normal => "NORMAL",
        EditorMode::Insert => "INSERT",
        EditorMode::Visual => "VISUAL",
        EditorMode::CommandPalette => "COMMAND",
    };

    let mode_style = match app.editor.mode {
        EditorMode::Normal => Style::default()
            .fg(theme.active_fg)
            .bg(theme.mode_normal)
            .add_modifier(Modifier::BOLD),
        EditorMode::Insert => Style::default()
            .fg(theme.active_fg)
            .bg(theme.mode_insert)
            .add_modifier(Modifier::BOLD),
        EditorMode::Visual => Style::default()
            .fg(theme.active_fg)
            .bg(theme.mode_visual)
            .add_modifier(Modifier::BOLD),
        EditorMode::CommandPalette => Style::default()
            .fg(theme.active_fg)
            .bg(theme.mode_command)
            .add_modifier(Modifier::BOLD),
    };

    let buffer_info = if let Some(buf) = app.current_buffer() {
        let language = match buf.language {
            crate::editor::buffer::Language::Java => "Java",
            crate::editor::buffer::Language::Xml => "XML",
            crate::editor::buffer::Language::Properties => "Properties",
            crate::editor::buffer::Language::Yaml => "YAML",
            crate::editor::buffer::Language::Plain => "Plain",
        };
        let modified = if buf.modified { " [+]" } else { "" };
        format!(
            "{}{} │ UTF-8 │ {} │ Ln {}, Col {} │ {}L",
            buf.filename(),
            modified,
            language,
            app.editor.cursor.line + 1,
            app.editor.cursor.col + 1,
            buf.line_count()
        )
    } else {
        "No file open".to_string()
    };

    let project_info = app
        .workspace
        .project
        .as_ref()
        .map(|project| format!("{}:{}", project.build_system.as_str(), project.name))
        .unwrap_or_default();

    let line = Line::from(vec![
        Span::styled(format!(" {} ", mode_str), mode_style),
        Span::styled(" ", Style::default()),
        Span::styled(buffer_info, Style::default().fg(theme.text)),
        Span::styled(" ", Style::default()),
        Span::styled(project_info, Style::default().fg(theme.muted)),
    ]);

    f.render_widget(
        Paragraph::new(line).style(Style::default().bg(theme.chrome_bg)),
        area,
    );
}
