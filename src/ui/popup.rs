use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};
use ratatui::Frame;

#[derive(Debug, Clone)]
pub enum ConfirmAction {
    CloseTab(usize),
}

#[derive(Debug)]
pub enum Popup {
    Message {
        title: String,
        message: String,
    },
    Confirm {
        title: String,
        message: String,
        action: ConfirmAction,
    },
    GotoLine {
        input: String,
    },
    Search {
        input: String,
    },
    OpenPath {
        input: String,
    },
    KeymapReference {
        scroll: usize,
    },
    RecentProjects {
        paths: Vec<String>,
        selected: usize,
        scroll: usize,
    },
    Replace {
        search: String,
        replace: String,
        active_field: usize, // 0 = search, 1 = replace
    },
}

struct KeymapSection {
    title: &'static str,
    entries: &'static [(&'static str, &'static str)],
}

const KEYMAP_SECTIONS: &[KeymapSection] = &[
    KeymapSection {
        title: "Navigation",
        entries: &[
            ("h / Left", "Move left"),
            ("j / Down", "Move down"),
            ("k / Up", "Move up"),
            ("l / Right", "Move right"),
            ("Ctrl+Left", "Word backward"),
            ("Ctrl+Right", "Word forward"),
            ("Home / End", "Line start / end"),
            ("PageUp / PageDown", "Scroll page"),
            ("g", "Go to top"),
            ("G", "Go to bottom"),
            ("Ctrl+G", "Go to line"),
        ],
    },
    KeymapSection {
        title: "Editing",
        entries: &[
            ("i", "Enter insert mode"),
            ("Esc", "Back to normal mode"),
            ("x", "Delete character"),
            ("d", "Delete line"),
            ("Ctrl+Z", "Undo"),
            ("Ctrl+Y", "Redo"),
            ("Ctrl+C", "Copy line"),
            ("Ctrl+X", "Cut line"),
            ("Ctrl+V", "Paste"),
            ("Tab", "Insert 4 spaces"),
            ("Enter", "New line (auto-indent)"),
            ("Backspace", "Delete backward"),
        ],
    },
    KeymapSection {
        title: "Search",
        entries: &[
            ("Ctrl+F", "Find in file"),
            ("Ctrl+H", "Find & Replace"),
            ("n", "Next match"),
            ("N", "Previous match"),
            ("Esc", "Clear search"),
        ],
    },
    KeymapSection {
        title: "File / Window",
        entries: &[
            ("Ctrl+S", "Save file"),
            ("Ctrl+W", "Close tab"),
            ("Ctrl+O", "Open file (sidebar)"),
            ("Alt+1", "Toggle sidebar"),
            ("Alt+2", "Focus editor"),
            ("Alt+3", "Toggle goals panel"),
            ("Alt+4", "Toggle bottom panel"),
            ("F6", "Cycle focus"),
            ("F10", "Toggle menu bar"),
            ("Ctrl+Tab", "Next tab"),
            (
                "Mouse drag splitters",
                "Resize sidebar, goals, and bottom panels",
            ),
            ("Alt+Shift+Arrows", "Resize the focused panel"),
        ],
    },
    KeymapSection {
        title: "Terminal",
        entries: &[
            ("Terminal tab", "Starts embedded shell"),
            ("Global shortcuts", "Still work while terminal is focused"),
            ("Alt+Left / Alt+Right", "Switch bottom panel tab"),
            ("F6", "Leave terminal focus"),
        ],
    },
    KeymapSection {
        title: "Build / Run / Debug",
        entries: &[
            ("F9", "Build project"),
            ("Shift+F9", "Debug start"),
            ("Shift+F10", "Run project"),
            ("F7", "Step into"),
            ("F8", "Step over"),
            ("Ctrl+F2", "Debug stop"),
            ("Ctrl+F8", "Toggle breakpoint"),
            ("Ctrl+Shift+P / Ctrl+P", "Command palette"),
            ("Ctrl+Shift+N / Ctrl+N", "Go to file"),
            ("Ctrl+Shift+O", "Go to class"),
            ("Ctrl+Shift+M", "Go to member"),
            ("Ctrl+Shift+G", "Open LazyGit"),
            ("Ctrl+Q", "Quit"),
        ],
    },
];

fn keymap_line_count() -> usize {
    let mut count = 0;
    for section in KEYMAP_SECTIONS {
        count += 1; // section header
        count += section.entries.len();
        count += 1; // blank line after section
    }
    count.saturating_sub(1) // no trailing blank
}

pub fn keymap_max_scroll() -> usize {
    keymap_line_count().saturating_sub(1)
}

pub fn draw(f: &mut Frame, popup: &Popup, area: Rect) {
    let width = 50.min(area.width);
    let height = 7.min(area.height);
    let x = (area.width.saturating_sub(width)) / 2;
    let y = area.height / 3;

    let popup_area = Rect::new(x, y, width, height);
    f.render_widget(Clear, popup_area);

    match popup {
        Popup::Message { title, message } => {
            let lines = vec![
                Line::from(""),
                Line::from(Span::styled(
                    format!("  {}", message),
                    Style::default().fg(Color::White),
                )),
                Line::from(""),
                Line::from(Span::styled(
                    "  Press Enter to close",
                    Style::default().fg(Color::DarkGray),
                )),
            ];
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title(format!(" {} ", title));
            let p = Paragraph::new(lines).block(block);
            f.render_widget(p, popup_area);
        }
        Popup::Confirm { title, message, .. } => {
            let lines = vec![
                Line::from(""),
                Line::from(Span::styled(
                    format!("  {}", message),
                    Style::default().fg(Color::White),
                )),
                Line::from(""),
                Line::from(vec![
                    Span::styled(
                        "  [Y]es ",
                        Style::default()
                            .fg(Color::Green)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" [N]o", Style::default().fg(Color::Red)),
                ]),
            ];
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title(format!(" {} ", title));
            let p = Paragraph::new(lines).block(block);
            f.render_widget(p, popup_area);
        }
        Popup::GotoLine { input } => {
            let lines = vec![
                Line::from(""),
                Line::from(vec![
                    Span::styled("  Go to line: ", Style::default().fg(Color::Cyan)),
                    Span::styled(input.clone(), Style::default().fg(Color::White)),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    "  Press Enter to go, Esc to cancel",
                    Style::default().fg(Color::DarkGray),
                )),
            ];
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan))
                .title(" Go to Line ");
            let p = Paragraph::new(lines).block(block);
            f.render_widget(p, popup_area);
            f.set_cursor_position((x + 14 + input.len() as u16, y + 2));
        }
        Popup::Search { input } => {
            let lines = vec![
                Line::from(""),
                Line::from(vec![
                    Span::styled("  Find: ", Style::default().fg(Color::Cyan)),
                    Span::styled(input.clone(), Style::default().fg(Color::White)),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    "  Enter to search, n/N to jump, Esc to close",
                    Style::default().fg(Color::DarkGray),
                )),
            ];
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan))
                .title(" Find ");
            let p = Paragraph::new(lines).block(block);
            f.render_widget(p, popup_area);
            f.set_cursor_position((x + 9 + input.len() as u16, y + 2));
        }
        Popup::OpenPath { input } => {
            let lines = vec![
                Line::from(""),
                Line::from(vec![
                    Span::styled("  Path: ", Style::default().fg(Color::Cyan)),
                    Span::styled(input.clone(), Style::default().fg(Color::White)),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    "  Enter to open, Esc to cancel",
                    Style::default().fg(Color::DarkGray),
                )),
            ];
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title(" Open Project ");
            let p = Paragraph::new(lines).block(block);
            f.render_widget(p, popup_area);
            f.set_cursor_position((x + 8 + input.len() as u16, y + 2));
        }
        Popup::KeymapReference { scroll } => {
            let width = 60.min(area.width);
            let height = 22.min(area.height);
            let kx = (area.width.saturating_sub(width)) / 2;
            let ky = (area.height.saturating_sub(height)) / 2;
            let keymap_area = Rect::new(kx, ky, width, height);
            f.render_widget(Clear, keymap_area);

            let inner_width = (width as usize).saturating_sub(2);
            let key_col_width = 20;
            let mut all_lines: Vec<Line> = Vec::new();

            for (si, section) in KEYMAP_SECTIONS.iter().enumerate() {
                if si > 0 {
                    all_lines.push(Line::from(""));
                }
                all_lines.push(Line::from(Span::styled(
                    format!("  {}", section.title),
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                )));
                for (key, desc) in section.entries {
                    let desc_pad = inner_width
                        .saturating_sub(key_col_width + 4)
                        .saturating_sub(key.len());
                    let row = format!("  {:2$}{}{:3$}", key, desc, key_col_width - 2, desc_pad);
                    all_lines.push(Line::from(Span::styled(
                        row,
                        Style::default().fg(Color::White),
                    )));
                }
            }

            let visible = height as usize;
            let total = all_lines.len();
            let scroll_val = (*scroll).min(total.saturating_sub(visible));
            let shown: Vec<Line> = all_lines
                .into_iter()
                .skip(scroll_val)
                .take(visible)
                .collect();

            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title(format!(
                    " Keymap Reference ({}/{}) ",
                    scroll_val
                        .saturating_add(1)
                        .min(total.saturating_sub(visible).saturating_add(1)),
                    total.saturating_sub(visible).saturating_add(1)
                ));
            let p = Paragraph::new(shown)
                .block(block)
                .wrap(Wrap { trim: false });
            f.render_widget(p, keymap_area);
        }
        Popup::Replace {
            search,
            replace,
            active_field,
        } => {
            let width = 50.min(area.width);
            let height = 9.min(area.height);
            let rx = (area.width.saturating_sub(width)) / 2;
            let ry = area.height / 3;
            let replace_area = Rect::new(rx, ry, width, height);
            f.render_widget(Clear, replace_area);

            let search_style = if *active_field == 0 {
                Style::default().fg(Color::Cyan)
            } else {
                Style::default().fg(Color::DarkGray)
            };
            let replace_style = if *active_field == 1 {
                Style::default().fg(Color::Cyan)
            } else {
                Style::default().fg(Color::DarkGray)
            };

            let lines = vec![
                Line::from(""),
                Line::from(vec![
                    Span::styled("  Find:    ", search_style),
                    Span::styled(search.clone(), Style::default().fg(Color::White)),
                ]),
                Line::from(vec![
                    Span::styled("  Replace: ", replace_style),
                    Span::styled(replace.clone(), Style::default().fg(Color::White)),
                ]),
                Line::from(""),
                Line::from(Span::styled(
                    "  Tab: switch  Enter: find  Ctrl+H: replace  Ctrl+A: all",
                    Style::default().fg(Color::DarkGray),
                )),
                Line::from(Span::styled(
                    "  Esc: close",
                    Style::default().fg(Color::DarkGray),
                )),
            ];
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan))
                .title(" Find & Replace ");
            let p = Paragraph::new(lines).block(block);
            f.render_widget(p, replace_area);

            let cursor_y = if *active_field == 0 { ry + 2 } else { ry + 3 };
            let cursor_x = rx
                + 12
                + if *active_field == 0 {
                    search.len()
                } else {
                    replace.len()
                } as u16;
            f.set_cursor_position((cursor_x, cursor_y));
        }
        Popup::RecentProjects {
            paths,
            selected,
            scroll,
        } => {
            let width = 60.min(area.width);
            let height = 16.min(area.height);
            let rx = (area.width.saturating_sub(width)) / 2;
            let ry = (area.height.saturating_sub(height)) / 2;
            let recent_area = Rect::new(rx, ry, width, height);
            f.render_widget(Clear, recent_area);

            let inner_width = (width as usize).saturating_sub(2);
            let visible = height as usize;
            let total = paths.len();
            let scroll_val = (*scroll).min(total.saturating_sub(visible));

            let mut lines: Vec<Line> = Vec::new();
            for (i, path_str) in paths.iter().enumerate() {
                let is_sel = i == *selected;
                let style = if is_sel {
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::White)
                };
                let display = if path_str.len() > inner_width.saturating_sub(4) {
                    let max = inner_width.saturating_sub(5);
                    format!("  ...{}", &path_str[path_str.len().saturating_sub(max)..])
                } else {
                    format!("  {}", path_str)
                };
                lines.push(Line::from(Span::styled(display, style)));
            }

            let shown: Vec<Line> = lines.into_iter().skip(scroll_val).take(visible).collect();

            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan))
                .title(" Open Recent ");
            let footer = Line::from(Span::styled(
                " Enter: open  Del: remove  Esc: cancel",
                Style::default().fg(Color::DarkGray),
            ));
            let mut content: Vec<Line> = shown;
            content.push(Line::from(""));
            content.push(footer);
            let p = Paragraph::new(content).block(block);
            f.render_widget(p, recent_area);
        }
    }
}
