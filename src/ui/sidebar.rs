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
    let entries = &app.workspace.file_tree.entries;
    let visible_height = area.height as usize;
    let scroll = app.workspace.tree_scroll as usize;
    let mut lines: Vec<Line> = Vec::new();

    let project_name = app
        .workspace
        .project
        .as_ref()
        .map(|project| project.name.clone())
        .unwrap_or_else(|| "Project".to_string());
    lines.push(Line::from(Span::styled(
        format!(" {} ", project_name),
        Style::default()
            .fg(theme.text)
            .add_modifier(Modifier::BOLD),
    )));

    for visible_index in 0..visible_height.saturating_sub(1) {
        let entry_index = scroll + visible_index;
        if entry_index >= entries.len() {
            break;
        }

        let entry = &entries[entry_index];
        let is_selected = entry_index == app.workspace.tree_selection
            && app.ui.focused_panel == FocusedPanel::Sidebar;
        let indent = "  ".repeat(entry.depth);
        let icon = if entry.is_dir {
            if entry.expanded { "▼" } else { "▸" }
        } else {
            " "
        };

        let style = if is_selected {
            Style::default().fg(theme.selected_fg).bg(theme.selected_bg)
        } else if entry.is_dir {
            Style::default().fg(theme.accent)
        } else {
            Style::default().fg(theme.text)
        };

        lines.push(Line::from(Span::styled(
            format!("{}{}{} {}", indent, icon, get_file_icon(&entry.name), entry.name),
            style,
        )));
    }

    let border_style = if app.ui.focused_panel == FocusedPanel::Sidebar {
        Style::default().fg(theme.accent)
    } else {
        Style::default().fg(theme.muted)
    };

    let block = Block::default()
        .borders(Borders::RIGHT)
        .border_style(border_style);
    f.render_widget(Paragraph::new(lines).block(block), area);
}

fn get_file_icon(name: &str) -> &'static str {
    if name.ends_with(".java") {
        "󰬙"
    } else if name == "pom.xml" {
        "M"
    } else if name.starts_with("build.gradle") {
        "G"
    } else if name.ends_with(".xml") {
        "X"
    } else if name.ends_with(".properties") {
        "P"
    } else if name.ends_with(".yml") || name.ends_with(".yaml") {
        "Y"
    } else {
        " "
    }
}
