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
        Style::default().fg(theme.text).add_modifier(Modifier::BOLD),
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
            if entry.expanded {
                "▼"
            } else {
                "▸"
            }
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
            format!(
                "{}{}{} {}",
                indent,
                icon,
                get_file_icon(&entry.name),
                entry.name
            ),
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
        "J"
    } else if name.ends_with(".js") || name.ends_with(".jsx") || name.ends_with(".mjs") {
        "j"
    } else if name.ends_with(".ts") || name.ends_with(".tsx") {
        "T"
    } else if name.ends_with(".py") || name.ends_with(".pyi") {
        "P"
    } else if name.ends_with(".rs") {
        "R"
    } else if name.ends_with(".go") {
        "G"
    } else if name.ends_with(".kt") || name.ends_with(".kts") {
        "K"
    } else if name.ends_with(".gradle") || name.ends_with(".groovy") {
        "g"
    } else if name.ends_with(".sql") {
        "S"
    } else if name.ends_with(".c") || name.ends_with(".h") {
        "C"
    } else if name.ends_with(".cpp") || name.ends_with(".hpp") || name.ends_with(".cc") {
        "+"
    } else if name.ends_with(".json") {
        "{"
    } else if name.ends_with(".toml") {
        "t"
    } else if name.ends_with(".html") || name.ends_with(".htm") {
        "H"
    } else if name.ends_with(".css") || name.ends_with(".scss") {
        "#"
    } else if name.ends_with(".sh") || name.ends_with(".bash") {
        "$"
    } else if name.ends_with(".md") || name.ends_with(".markdown") || name == "pom.xml" {
        "M"
    } else if name.starts_with("build.gradle") {
        "G"
    } else if name == "Cargo.toml" {
        "R"
    } else if name == "package.json" {
        "N"
    } else if name == "Makefile" || name == "GNUmakefile" {
        "m"
    } else if name == "Dockerfile" || name == "Containerfile" {
        "D"
    } else if name == ".gitignore" || name == ".dockerignore" || name == ".gitattributes" {
        "!"
    } else if name.ends_with(".xml") || name.ends_with(".fxml") || name.ends_with(".svg") {
        "X"
    } else if name.ends_with(".properties")
        || name.ends_with(".ini")
        || name.ends_with(".cfg")
        || name.ends_with(".conf")
        || name == ".editorconfig"
        || name.starts_with(".env")
    {
        "p"
    } else if name.ends_with(".yml") || name.ends_with(".yaml") {
        "Y"
    } else {
        " "
    }
}
