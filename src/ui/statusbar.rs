use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

use crate::app::{App, EditorMode, FocusedPanel, PanelTab};

pub fn draw(f: &mut Frame, app: &App, area: Rect) {
    let theme = &app.config.theme;
    f.render_widget(
        Block::default().style(Style::default().bg(theme.chrome_bg)),
        area,
    );

    let mode_str = match (app.ui.focused_panel, app.ui.panel_tab, app.editor.mode) {
        (FocusedPanel::BottomPanel, PanelTab::Terminal, _) => "TERMINAL",
        (_, _, EditorMode::Normal) => "NORMAL",
        (_, _, EditorMode::Insert) => "INSERT",
        (_, _, EditorMode::Visual) => "VISUAL",
        (_, _, EditorMode::CommandPalette) => "COMMAND",
    };

    let mode_style = match (app.ui.focused_panel, app.ui.panel_tab, app.editor.mode) {
        (FocusedPanel::BottomPanel, PanelTab::Terminal, _) => Style::default()
            .fg(theme.active_fg)
            .bg(theme.accent)
            .add_modifier(Modifier::BOLD),
        (_, _, EditorMode::Normal) => Style::default()
            .fg(theme.active_fg)
            .bg(theme.mode_normal)
            .add_modifier(Modifier::BOLD),
        (_, _, EditorMode::Insert) => Style::default()
            .fg(theme.active_fg)
            .bg(theme.mode_insert)
            .add_modifier(Modifier::BOLD),
        (_, _, EditorMode::Visual) => Style::default()
            .fg(theme.active_fg)
            .bg(theme.mode_visual)
            .add_modifier(Modifier::BOLD),
        (_, _, EditorMode::CommandPalette) => Style::default()
            .fg(theme.active_fg)
            .bg(theme.mode_command)
            .add_modifier(Modifier::BOLD),
    };

    let buffer_info = if app.ui.focused_panel == FocusedPanel::BottomPanel
        && app.ui.panel_tab == PanelTab::Terminal
    {
        format!(
            "{} │ {}x{}",
            app.terminal.shell,
            app.terminal_view_width(),
            app.terminal_view_height()
        )
    } else if let Some(buf) = app.current_buffer() {
        let language = match buf.language {
            crate::editor::buffer::Language::Java => "Java",
            crate::editor::buffer::Language::JavaScript => "JavaScript",
            crate::editor::buffer::Language::TypeScript => "TypeScript",
            crate::editor::buffer::Language::Python => "Python",
            crate::editor::buffer::Language::Rust => "Rust",
            crate::editor::buffer::Language::Go => "Go",
            crate::editor::buffer::Language::C => "C",
            crate::editor::buffer::Language::Cpp => "C++",
            crate::editor::buffer::Language::Kotlin => "Kotlin",
            crate::editor::buffer::Language::Groovy => "Groovy",
            crate::editor::buffer::Language::Sql => "SQL",
            crate::editor::buffer::Language::Json => "JSON",
            crate::editor::buffer::Language::Yaml => "YAML",
            crate::editor::buffer::Language::Html => "HTML",
            crate::editor::buffer::Language::Css => "CSS",
            crate::editor::buffer::Language::Bash => "Bash",
            crate::editor::buffer::Language::Toml => "TOML",
            crate::editor::buffer::Language::Xml => "XML",
            crate::editor::buffer::Language::Properties => "Properties",
            crate::editor::buffer::Language::GitConfig => "Git Config",
            crate::editor::buffer::Language::Dockerfile => "Dockerfile",
            crate::editor::buffer::Language::Markdown => "Markdown",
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
