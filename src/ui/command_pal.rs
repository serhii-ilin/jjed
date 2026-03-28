use fuzzy_matcher::FuzzyMatcher;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use crate::actions::Action;
use crate::app::App;
use crate::navigation::NavigationScope;

#[derive(Debug)]
pub struct CommandPalette {
    pub query: String,
    pub results: Vec<CommandEntry>,
    pub selected: usize,
    pub mode: PaletteMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteMode {
    Command,   // Ctrl+Shift+P — actions
    File,      // Ctrl+Shift+N — files
    Class,     // Ctrl+Shift+O — classes
    Member,    // Ctrl+Shift+M — methods/fields
}

#[derive(Debug, Clone)]
pub struct CommandEntry {
    pub label: String,
    pub description: String,
    pub action: Action,
}

impl CommandPalette {
    pub fn new(mode: PaletteMode) -> Self {
        Self {
            query: String::new(),
            results: Vec::new(),
            selected: 0,
            mode,
        }
    }

    pub fn input(&mut self, ch: char) {
        self.query.push(ch);
        self.selected = 0;
    }

    pub fn backspace(&mut self) {
        self.query.pop();
        self.selected = 0;
    }

    pub fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
        }
    }

    pub fn move_down(&mut self) {
        if self.selected + 1 < self.results.len() {
            self.selected += 1;
        }
    }
}

pub fn refresh_for_app(app: &mut App) {
    let (mode, query) = match app.ui.command_palette.as_ref() {
        Some(cp) => (cp.mode.clone(), cp.query.clone()),
        None => return,
    };

    let results = build_results(app, &mode, &query);
    if let Some(cp) = app.ui.command_palette.as_mut() {
        cp.results = results;
        if cp.selected >= cp.results.len() {
            cp.selected = cp.results.len().saturating_sub(1);
        }
    }
}

fn build_results(app: &App, mode: &PaletteMode, query: &str) -> Vec<CommandEntry> {
    match mode {
        PaletteMode::Command => build_command_results(query),
        PaletteMode::File => build_navigation_results(app, NavigationScope::File, query),
        PaletteMode::Class => build_navigation_results(app, NavigationScope::Class, query),
        PaletteMode::Member => build_navigation_results(app, NavigationScope::Member, query),
    }
}

fn build_command_results(query: &str) -> Vec<CommandEntry> {
    let matcher = fuzzy_matcher::skim::SkimMatcherV2::default().ignore_case();
    let mut scored: Vec<(i64, usize)> = crate::actions::COMMANDS
        .iter()
        .enumerate()
        .filter_map(|(idx, command)| {
            if query.trim().is_empty() {
                Some((0, idx))
            } else {
                matcher
                    .fuzzy_match(&format!("{} {}", command.label, command.description), query)
                    .map(|score| (score, idx))
            }
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    scored
        .into_iter()
        .map(|(_, idx)| &crate::actions::COMMANDS[idx])
        .take(20)
        .map(|command| CommandEntry {
            label: command.label.to_string(),
            description: command.description.to_string(),
            action: command.action.clone(),
        })
        .collect()
}

fn build_navigation_results(
    app: &App,
    scope: NavigationScope,
    query: &str,
) -> Vec<CommandEntry> {
    app.workspace
        .navigation
        .search(scope, query, 20)
        .into_iter()
        .map(|item| CommandEntry {
            label: item.label.clone(),
            description: item.detail.clone(),
            action: Action::OpenLocation {
                path: item.path,
                line: item.line,
                col: item.col,
            },
        })
        .collect()
}

pub fn draw(f: &mut Frame, cp: &CommandPalette, area: Rect) {
    let width = 60.min(area.width);
    let height = 15.min(area.height);
    let x = (area.width.saturating_sub(width)) / 2;
    let y = area.height / 4;

    let popup_area = Rect::new(x, y, width, height);

    f.render_widget(Clear, popup_area);

    let prompt = match cp.mode {
        PaletteMode::Command => "> ",
        PaletteMode::File => "file> ",
        PaletteMode::Class => "class> ",
        PaletteMode::Member => "member> ",
    };

    let input_line = Line::from(vec![
        Span::styled(prompt, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
        Span::styled(&cp.query, Style::default().fg(Color::White)),
    ]);

    let mut lines = vec![input_line, Line::from("")];

    for (i, entry) in cp.results.iter().take(12).enumerate() {
        let is_selected = i == cp.selected;
        let style = if is_selected {
            Style::default().fg(Color::Black).bg(Color::Cyan)
        } else {
            Style::default().fg(Color::White)
        };
        lines.push(Line::from(Span::styled(
            format!("  {} {}", entry.label,
                if entry.description.is_empty() { String::new() } else { format!("({})", entry.description) }),
            style,
        )));
    }

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan))
        .title(match cp.mode {
            PaletteMode::Command => " Command Palette ",
            PaletteMode::File => " Go to File ",
            PaletteMode::Class => " Go to Class ",
            PaletteMode::Member => " Go to Member ",
        });

    let p = Paragraph::new(lines).block(block);
    f.render_widget(p, popup_area);

    // Set cursor in the input field
    f.set_cursor_position((x + 2 + prompt.len() as u16 + cp.query.len() as u16, y + 1));
}
