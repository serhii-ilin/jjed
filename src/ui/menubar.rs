use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};

use crate::actions::Action;
use crate::app::{App, FocusedPanel};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuId {
    File,
    Edit,
    Navigate,
    Build,
    Help,
}

const MENUS: [(MenuId, &str, char); 5] = [
    (MenuId::File, " File ", 'F'),
    (MenuId::Edit, " Edit ", 'E'),
    (MenuId::Navigate, " Navigate ", 'N'),
    (MenuId::Build, " Build ", 'B'),
    (MenuId::Help, " Help ", 'H'),
];

#[derive(Debug, Clone)]
struct MenuItem {
    label: &'static str,
    shortcut: &'static str,
    action: Option<Action>,
    separator_after: bool,
}

const FILE_ITEMS: &[MenuItem] = &[
    MenuItem {
        label: "Open File...",
        shortcut: "Ctrl+O",
        action: Some(Action::FocusSidebar),
        separator_after: false,
    },
    MenuItem {
        label: "Open Project...",
        shortcut: "",
        action: Some(Action::OpenProjectPrompt),
        separator_after: true,
    },
    MenuItem {
        label: "Save",
        shortcut: "Ctrl+S",
        action: Some(Action::SaveCurrent),
        separator_after: false,
    },
    MenuItem {
        label: "Save All",
        shortcut: "Ctrl+Shift+S",
        action: Some(Action::SaveCurrent),
        separator_after: true,
    },
    MenuItem {
        label: "Close Tab",
        shortcut: "Ctrl+W",
        action: Some(Action::CloseCurrentTab),
        separator_after: false,
    },
    MenuItem {
        label: "Open LazyGit",
        shortcut: "Ctrl+Shift+G",
        action: Some(Action::OpenLazyGit),
        separator_after: true,
    },
    MenuItem {
        label: "Quit",
        shortcut: "Ctrl+Q",
        action: Some(Action::Quit),
        separator_after: false,
    },
];

const EDIT_ITEMS: &[MenuItem] = &[
    MenuItem {
        label: "Undo",
        shortcut: "Ctrl+Z",
        action: Some(Action::ShowMessage {
            title: "Not Implemented",
            message: "Undo is not yet implemented.",
        }),
        separator_after: false,
    },
    MenuItem {
        label: "Redo",
        shortcut: "Ctrl+Shift+Z",
        action: Some(Action::ShowMessage {
            title: "Not Implemented",
            message: "Redo is not yet implemented.",
        }),
        separator_after: true,
    },
    MenuItem {
        label: "Cut",
        shortcut: "Ctrl+X",
        action: Some(Action::ShowMessage {
            title: "Not Implemented",
            message: "Cut is not yet implemented.",
        }),
        separator_after: false,
    },
    MenuItem {
        label: "Copy",
        shortcut: "Ctrl+C",
        action: Some(Action::ShowMessage {
            title: "Not Implemented",
            message: "Copy is not yet implemented.",
        }),
        separator_after: false,
    },
    MenuItem {
        label: "Paste",
        shortcut: "Ctrl+V",
        action: Some(Action::ShowMessage {
            title: "Not Implemented",
            message: "Paste is not yet implemented.",
        }),
        separator_after: true,
    },
    MenuItem {
        label: "Find...",
        shortcut: "Ctrl+F",
        action: Some(Action::ShowSearch),
        separator_after: false,
    },
    MenuItem {
        label: "Replace...",
        shortcut: "Ctrl+R",
        action: Some(Action::ShowMessage {
            title: "Not Implemented",
            message: "Replace is not yet implemented.",
        }),
        separator_after: false,
    },
];

const NAV_ITEMS: &[MenuItem] = &[
    MenuItem {
        label: "Go to Line...",
        shortcut: "Ctrl+G",
        action: Some(Action::ShowGotoLine),
        separator_after: false,
    },
    MenuItem {
        label: "Go to File...",
        shortcut: "Ctrl+Shift+N",
        action: Some(Action::OpenCommandPaletteFiles),
        separator_after: false,
    },
    MenuItem {
        label: "Go to Class...",
        shortcut: "Ctrl+Shift+O",
        action: Some(Action::OpenCommandPaletteClasses),
        separator_after: false,
    },
    MenuItem {
        label: "Go to Member...",
        shortcut: "Ctrl+Shift+M",
        action: Some(Action::OpenCommandPaletteMembers),
        separator_after: false,
    },
    MenuItem {
        label: "Go to Definition",
        shortcut: "Ctrl+B",
        action: Some(Action::ShowMessage {
            title: "Not Implemented",
            message: "Go to Definition is not yet implemented.",
        }),
        separator_after: false,
    },
    MenuItem {
        label: "Find Usages",
        shortcut: "Alt+F7",
        action: Some(Action::ShowMessage {
            title: "Not Implemented",
            message: "Find Usages is not yet implemented.",
        }),
        separator_after: true,
    },
    MenuItem {
        label: "Toggle Sidebar",
        shortcut: "Alt+1",
        action: Some(Action::ToggleSidebar),
        separator_after: false,
    },
    MenuItem {
        label: "Command Palette...",
        shortcut: "Ctrl+Shift+P",
        action: Some(Action::OpenCommandPaletteCommands),
        separator_after: false,
    },
];

const BUILD_ITEMS: &[MenuItem] = &[
    MenuItem {
        label: "Build Project",
        shortcut: "F9",
        action: Some(Action::BuildProject),
        separator_after: false,
    },
    MenuItem {
        label: "Rebuild Project",
        shortcut: "Ctrl+F9",
        action: Some(Action::BuildProject),
        separator_after: true,
    },
    MenuItem {
        label: "Run",
        shortcut: "Shift+F10",
        action: Some(Action::RunProject),
        separator_after: false,
    },
    MenuItem {
        label: "Run Tests",
        shortcut: "",
        action: Some(Action::TestProject),
        separator_after: false,
    },
];

const HELP_ITEMS: &[MenuItem] = &[
    MenuItem {
        label: "About jjed",
        shortcut: "",
        action: Some(Action::ShowMessage {
            title: "About jjed",
            message: "jjed v0.1.0 - Console IDE for Java",
        }),
        separator_after: false,
    },
    MenuItem {
        label: "Keymap Reference",
        shortcut: "",
        action: Some(Action::ShowMessage {
            title: "Keymap Reference",
            message: "Normal: hjkl/arrows move, i=insert, x=del, d=del line\nInsert: Esc=normal, auto-indent, bracket close\nCtrl+S=save  Ctrl+W=close  Ctrl+G=goto line\nCtrl+F=find  Ctrl+Shift+P=palette  Alt+1=sidebar\nF9=build  Shift+F10=run  F6=switch focus",
        }),
        separator_after: false,
    },
];

fn items_for(id: MenuId) -> &'static [MenuItem] {
    match id {
        MenuId::File => FILE_ITEMS,
        MenuId::Edit => EDIT_ITEMS,
        MenuId::Navigate => NAV_ITEMS,
        MenuId::Build => BUILD_ITEMS,
        MenuId::Help => HELP_ITEMS,
    }
}

#[derive(Debug, Clone, Default)]
pub struct MenuState {
    pub open: bool,
    pub active_menu: Option<MenuId>,
    pub selected_item: usize,
}

impl MenuState {
    pub fn open_menu(&mut self, id: MenuId) {
        self.open = true;
        self.active_menu = Some(id);
        self.selected_item = 0;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.active_menu = None;
        self.selected_item = 0;
    }

    pub fn is_open(&self) -> bool {
        self.open && self.active_menu.is_some()
    }
}

pub fn dropdown_rect(menu_bar_area: Rect, menu_id: MenuId, dropdown_width: u16) -> Rect {
    let items = items_for(menu_id);
    let sep_count = items.iter().filter(|i| i.separator_after).count();
    let inner_rows = items.len() + sep_count;
    let height = (inner_rows + 2) as u16;

    let menu_idx = MENUS
        .iter()
        .position(|(id, _, _)| *id == menu_id)
        .unwrap_or(0);
    let mut x: u16 = 0;
    for (i, (_, label, _)) in MENUS.iter().enumerate() {
        if i == menu_idx {
            break;
        }
        x += label.len() as u16;
    }

    let max_x = menu_bar_area.width.saturating_sub(dropdown_width);
    if x > max_x {
        x = max_x;
    }

    Rect::new(x, 1, dropdown_width, height)
}

pub fn draw_bar(f: &mut Frame, app: &App, area: Rect) {
    let theme = &app.config.theme;
    let mut spans: Vec<Span> = Vec::new();
    let is_focused = app.ui.focused_panel == FocusedPanel::Menu;

    for (id, label, _) in MENUS.iter() {
        let is_active = app.ui.menu_state.active_menu == Some(*id);
        let style = if is_active {
            Style::default()
                .fg(theme.active_fg)
                .bg(theme.active_bg)
                .add_modifier(Modifier::BOLD)
        } else if is_focused && !app.ui.menu_state.open {
            Style::default()
                .fg(theme.text)
                .bg(theme.chrome_bg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.text).bg(theme.chrome_bg)
        };
        spans.push(Span::styled((*label).to_string(), style));
    }

    let right = Span::styled(
        " jjed ",
        Style::default()
            .fg(theme.accent)
            .bg(theme.chrome_bg)
            .add_modifier(Modifier::BOLD),
    );
    let total_len: usize = MENUS.iter().map(|(_, label, _)| label.len()).sum();
    if (total_len as u16) < area.width {
        let pad = area.width.saturating_sub(total_len as u16).saturating_sub(6);
        spans.push(Span::styled(
            " ".repeat(pad as usize),
            Style::default().bg(theme.chrome_bg),
        ));
        spans.push(right);
    }

    let line = Line::from(spans);
    let paragraph = Paragraph::new(line).style(Style::default().bg(theme.chrome_bg));
    f.render_widget(paragraph, area);
}

pub fn draw_dropdown(f: &mut Frame, app: &App, screen: Rect) {
    let Some(active_id) = app.ui.menu_state.active_menu else {
        return;
    };

    let theme = &app.config.theme;
    let items = items_for(active_id);
    let rect = dropdown_rect(screen, active_id, app.config.layout.dropdown_width);
    f.render_widget(Clear, rect);

    let mut lines: Vec<Line> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let is_selected = index == app.ui.menu_state.selected_item;
        let style = if is_selected {
            Style::default().fg(theme.selected_fg).bg(theme.selected_bg)
        } else {
            Style::default().fg(theme.text).bg(theme.surface_bg)
        };

        let inner_width = rect.width.saturating_sub(2) as usize;
        let gap_len = inner_width.saturating_sub(item.label.len() + item.shortcut.len() + 2);
        let row = format!(" {}{}{}", item.label, " ".repeat(gap_len), item.shortcut);
        lines.push(Line::from(Span::styled(row, style)));

        if item.separator_after {
            lines.push(Line::from(Span::styled(
                "─".repeat(inner_width),
                Style::default().fg(theme.muted).bg(theme.surface_bg),
            )));
        }
    }

    let inner = Paragraph::new(lines).style(Style::default().bg(theme.surface_bg));
    f.render_widget(inner, rect);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(theme.text));
    f.render_widget(block, rect);
}

pub fn draw(f: &mut Frame, app: &App, area: Rect) {
    draw_bar(f, app, area);
}

pub fn hit_test_menu(col: u16) -> Option<MenuId> {
    let mut x: u16 = 0;
    for (id, label, _) in MENUS.iter() {
        let width = label.len() as u16;
        if col >= x && col < x + width {
            return Some(*id);
        }
        x += width;
    }
    None
}

pub fn hit_test_dropdown(menu: MenuId, visual_row: u16) -> Option<usize> {
    let items = items_for(menu);
    let mut row = 0u16;
    for (index, item) in items.iter().enumerate() {
        if row == visual_row {
            return Some(index);
        }
        row += 1;
        if item.separator_after {
            row += 1;
        }
    }
    None
}

pub fn menu_count() -> usize {
    MENUS.len()
}

pub fn menu_id_by_index(index: usize) -> Option<MenuId> {
    MENUS.get(index).map(|(id, _, _)| *id)
}

pub fn menu_index_by_id(id: MenuId) -> Option<usize> {
    MENUS.iter().position(|(menu_id, _, _)| *menu_id == id)
}

pub fn menu_for_accel(key: char) -> Option<MenuId> {
    let lower = key.to_ascii_lowercase();
    MENUS.iter().find_map(|(id, _, accel)| {
        if accel.to_ascii_lowercase() == lower {
            Some(*id)
        } else {
            None
        }
    })
}

pub fn items_count(menu: MenuId) -> usize {
    items_for(menu).len()
}

pub fn next_item(menu: MenuId, current: usize) -> usize {
    let count = items_count(menu);
    if count == 0 {
        0
    } else {
        (current + 1).min(count - 1)
    }
}

pub fn prev_item(_menu: MenuId, current: usize) -> usize {
    current.saturating_sub(1)
}

pub fn action_at(menu: MenuId, index: usize) -> Option<Action> {
    items_for(menu)
        .get(index)
        .and_then(|item| item.action.clone())
}
