pub mod command_pal;
pub mod editor_pane;
pub mod menubar;
pub mod panel;
pub mod popup;
pub mod sidebar;
pub mod statusbar;
pub mod tabs;

use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::Frame;

use crate::app::App;

pub fn draw(f: &mut Frame, app: &mut App) {
    let size = f.area();
    app.set_screen_size(size.width, size.height);

    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(app.panel_height()),
            Constraint::Length(1),
        ])
        .split(size);

    menubar::draw(f, app, outer[0]);

    let main = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(if app.ui.sidebar_visible {
            vec![Constraint::Length(app.sidebar_width()), Constraint::Min(0)]
        } else {
            vec![Constraint::Length(0), Constraint::Min(0)]
        })
        .split(outer[1]);

    if app.ui.sidebar_visible {
        sidebar::draw(f, app, main[0]);
    }

    let editor_area = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(main[1]);

    tabs::draw(f, app, editor_area[0]);
    editor_pane::draw(f, app, editor_area[1]);

    if app.ui.panel_visible {
        panel::draw(f, app, outer[2]);
    }

    statusbar::draw(f, app, outer[3]);

    if app.ui.menu_state.is_open() {
        menubar::draw_dropdown(f, app, size);
    }

    if let Some(ref command_palette) = app.ui.command_palette {
        command_pal::draw(f, command_palette, size);
    }

    if let Some(ref popup) = app.ui.popup {
        popup::draw(f, popup, size);
    }
}
