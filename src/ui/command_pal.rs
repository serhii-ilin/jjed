use fuzzy_matcher::FuzzyMatcher;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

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
    RunTarget, // select a main class to run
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

#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod tests {
    use super::*;

    #[test]
    fn test_new() {
        let cp = CommandPalette::new(PaletteMode::Command);
        assert_eq!(cp.query, "");
        assert!(cp.results.is_empty());
        assert_eq!(cp.selected, 0);
        assert_eq!(cp.mode, PaletteMode::Command);
    }

    #[test]
    fn test_input() {
        let mut cp = CommandPalette::new(PaletteMode::Command);
        cp.input('h');
        cp.input('e');
        assert_eq!(cp.query, "he");
    }

    #[test]
    fn test_backspace() {
        let mut cp = CommandPalette::new(PaletteMode::Command);
        cp.input('a');
        cp.input('b');
        cp.backspace();
        assert_eq!(cp.query, "a");
    }

    #[test]
    fn test_backspace_empty() {
        let mut cp = CommandPalette::new(PaletteMode::Command);
        cp.backspace(); // should not panic
        assert_eq!(cp.query, "");
    }

    #[test]
    fn test_move_up() {
        let mut cp = CommandPalette::new(PaletteMode::Command);
        cp.selected = 3;
        cp.move_up();
        assert_eq!(cp.selected, 2);
    }

    #[test]
    fn test_move_up_at_zero() {
        let mut cp = CommandPalette::new(PaletteMode::Command);
        cp.selected = 0;
        cp.move_up();
        assert_eq!(cp.selected, 0);
    }

    #[test]
    fn test_move_down() {
        let mut cp = CommandPalette::new(PaletteMode::Command);
        cp.results = vec![
            CommandEntry {
                label: "a".to_string(),
                description: "".to_string(),
                action: Action::Undo,
            },
            CommandEntry {
                label: "b".to_string(),
                description: "".to_string(),
                action: Action::Redo,
            },
        ];
        cp.selected = 0;
        cp.move_down();
        assert_eq!(cp.selected, 1);
    }

    #[test]
    fn test_move_down_at_end() {
        let mut cp = CommandPalette::new(PaletteMode::Command);
        cp.results = vec![CommandEntry {
            label: "a".to_string(),
            description: "".to_string(),
            action: Action::Undo,
        }];
        cp.selected = 0;
        cp.move_down();
        assert_eq!(cp.selected, 0);
    }

    #[test]
    fn test_input_resets_selected() {
        let mut cp = CommandPalette::new(PaletteMode::Command);
        cp.selected = 5;
        cp.input('x');
        assert_eq!(cp.selected, 0);
    }

    #[test]
    fn test_backspace_resets_selected() {
        let mut cp = CommandPalette::new(PaletteMode::Command);
        cp.input('a');
        cp.selected = 5;
        cp.backspace();
        assert_eq!(cp.selected, 0);
    }

    #[test]
    fn test_mode_variants() {
        let _ = PaletteMode::Command;
        let _ = PaletteMode::File;
        let _ = PaletteMode::Class;
        let _ = PaletteMode::Member;
        let _ = PaletteMode::RunTarget;
    }

    #[test]
    fn test_build_command_results_empty_query() {
        let results = build_command_results("");
        // Should return all commands (up to 20)
        assert!(!results.is_empty());
        assert!(results.len() <= 20);
    }

    #[test]
    fn test_build_command_results_filtered() {
        let results = build_command_results("undo");
        // Should find at least the Undo command
        assert!(!results.is_empty());
        let labels: Vec<_> = results.iter().map(|r| r.label.as_str()).collect();
        assert!(labels.iter().any(|l| l.to_lowercase().contains("undo")));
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
        PaletteMode::RunTarget => build_run_target_results(app, query),
    }
}

fn build_run_target_results(app: &App, query: &str) -> Vec<CommandEntry> {
    let project_dir = match app.workspace.project.as_ref() {
        Some(p) => p.root_dir.clone(),
        None => return Vec::new(),
    };
    let mains = crate::project::java_run::discover_main_classes(&project_dir);
    let matcher = fuzzy_matcher::skim::SkimMatcherV2::default().ignore_case();
    let mut scored: Vec<(i64, usize)> = mains
        .iter()
        .enumerate()
        .filter_map(|(idx, mc)| {
            if query.trim().is_empty() {
                Some((0, idx))
            } else {
                matcher
                    .fuzzy_match(&mc.fqn, query)
                    .map(|score| (score, idx))
            }
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    scored
        .into_iter()
        .map(|(_, idx)| &mains[idx])
        .take(20)
        .map(|mc| CommandEntry {
            label: mc.fqn.clone(),
            description: mc.source_file.to_string_lossy().into_owned(),
            action: Action::RunProjectWithMain {
                main_class: mc.fqn.clone(),
            },
        })
        .collect()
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

fn build_navigation_results(app: &App, scope: NavigationScope, query: &str) -> Vec<CommandEntry> {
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
        PaletteMode::RunTarget => "run> ",
    };

    let input_line = Line::from(vec![
        Span::styled(
            prompt,
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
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
            format!(
                "  {} {}",
                entry.label,
                if entry.description.is_empty() {
                    String::new()
                } else {
                    format!("({})", entry.description)
                }
            ),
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
            PaletteMode::RunTarget => " Select Main Class ",
        });

    let p = Paragraph::new(lines).block(block);
    f.render_widget(p, popup_area);

    // Set cursor in the input field
    f.set_cursor_position((x + 2 + prompt.len() as u16 + cp.query.len() as u16, y + 1));
}
