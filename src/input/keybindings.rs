use crossterm::event::{KeyCode, KeyModifiers, MouseEvent, MouseEventKind};

use crate::actions::{dispatch, Action};
use crate::app::{App, EditorMode, FocusedPanel, PanelTab};
use crate::event::{AppEvent, EventSender, JobResult};

pub fn handle_event(app: &mut App, event: &AppEvent, events: &EventSender) {
    match event {
        AppEvent::Key(key) => handle_key(app, key.modifiers, key.code, events),
        AppEvent::Mouse(mouse) => handle_mouse(app, mouse, events),
        AppEvent::Resize(width, height) => app.set_screen_size(*width, *height),
        AppEvent::JobFinished(result) => handle_job_finished(app, result),
    }
}

fn handle_job_finished(app: &mut App, result: &JobResult) {
    if !app.jobs.build_output.ends_with("\n\n") && !app.jobs.build_output.is_empty() {
        app.jobs.build_output.push('\n');
    }
    app.jobs
        .build_output
        .push_str(&format!("{}\n", result.output.trim_end()));
    if !matches!(result.kind, crate::event::JobKind::Run) {
        app.jobs.problems = result.diagnostics.clone();
    }
    if !result.success {
        app.ui.panel_visible = true;
        app.ui.panel_tab = PanelTab::Build;
    }
    app.jobs.active = None;
}

fn handle_key(app: &mut App, mods: KeyModifiers, code: KeyCode, events: &EventSender) {
    if app.ui.command_palette.is_some() {
        handle_command_palette(app, code, events);
        return;
    }
    if app.ui.popup.is_some() {
        handle_popup(app, code, events);
        return;
    }
    if app.ui.menu_state.is_open() {
        handle_menu_keys(app, code, events);
        return;
    }

    let ctrl = mods.contains(KeyModifiers::CONTROL);
    let alt = mods.contains(KeyModifiers::ALT);
    let shift = mods.contains(KeyModifiers::SHIFT);

    match (ctrl, alt, shift, code) {
        (true, _, _, KeyCode::Char('P')) | (true, _, _, KeyCode::Char('p')) => {
            dispatch(app, Action::OpenCommandPaletteCommands, events);
            return;
        }
        (true, _, _, KeyCode::Char('N')) | (true, _, _, KeyCode::Char('n')) => {
            dispatch(app, Action::OpenCommandPaletteFiles, events);
            return;
        }
        (true, _, true, KeyCode::Char('O')) => {
            dispatch(app, Action::OpenCommandPaletteClasses, events);
            return;
        }
        (true, _, true, KeyCode::Char('M')) => {
            dispatch(app, Action::OpenCommandPaletteMembers, events);
            return;
        }
        (true, _, true, KeyCode::Char('G')) => {
            dispatch(app, Action::OpenLazyGit, events);
            return;
        }
        (true, _, _, KeyCode::Char('c')) | (true, _, _, KeyCode::Char('q')) => {
            dispatch(app, Action::Quit, events);
            return;
        }
        (true, _, _, KeyCode::Char('s')) => {
            dispatch(app, Action::SaveCurrent, events);
            return;
        }
        (true, _, _, KeyCode::Char('w')) => {
            dispatch(app, Action::CloseCurrentTab, events);
            return;
        }
        (true, _, _, KeyCode::Char('g')) => {
            dispatch(app, Action::ShowGotoLine, events);
            return;
        }
        (true, _, _, KeyCode::Char('f')) => {
            dispatch(app, Action::ShowSearch, events);
            return;
        }
        (true, false, false, KeyCode::Char('o')) => {
            dispatch(app, Action::FocusSidebar, events);
            return;
        }
        (_, true, _, KeyCode::Char('1')) => {
            dispatch(app, Action::ToggleSidebar, events);
            return;
        }
        (_, true, _, KeyCode::Char('4')) => {
            dispatch(app, Action::ToggleBottomPanel, events);
            return;
        }
        (false, true, false, KeyCode::Char(ch)) => {
            if let Some(menu_id) = crate::ui::menubar::menu_for_accel(ch) {
                app.ui.menu_state.open_menu(menu_id);
                app.ui.focused_panel = FocusedPanel::Menu;
                return;
            }
        }
        (_, _, _, KeyCode::F(6)) => {
            app.ui.focused_panel = match app.ui.focused_panel {
                FocusedPanel::Editor => FocusedPanel::Sidebar,
                FocusedPanel::Sidebar => {
                    if app.ui.panel_visible {
                        FocusedPanel::BottomPanel
                    } else {
                        FocusedPanel::Editor
                    }
                }
                FocusedPanel::BottomPanel => FocusedPanel::Editor,
                FocusedPanel::Menu | FocusedPanel::Tabs => FocusedPanel::Editor,
            };
            return;
        }
        (_, _, _, KeyCode::F(9)) => {
            dispatch(app, Action::BuildProject, events);
            return;
        }
        (_, _, true, KeyCode::F(10)) => {
            dispatch(app, Action::RunProject, events);
            return;
        }
        (_, _, false, KeyCode::F(10)) => {
            if app.ui.focused_panel == FocusedPanel::Menu && !app.ui.menu_state.is_open() {
                crate::ui::menubar::menu_id_by_index(0).map(|id| app.ui.menu_state.open_menu(id));
            } else if app.ui.focused_panel == FocusedPanel::Menu {
                app.ui.menu_state.close();
                app.ui.focused_panel = FocusedPanel::Editor;
            } else {
                app.ui.focused_panel = FocusedPanel::Menu;
                crate::ui::menubar::menu_id_by_index(0).map(|id| app.ui.menu_state.open_menu(id));
            }
            return;
        }
        (true, _, _, KeyCode::Tab) => {
            app.next_tab();
            return;
        }
        _ => {}
    }

    match app.ui.focused_panel {
        FocusedPanel::Editor => handle_editor_keys(app, ctrl, alt, code),
        FocusedPanel::Sidebar => handle_sidebar_keys(app, code),
        FocusedPanel::BottomPanel => handle_bottom_panel_keys(app, code),
        FocusedPanel::Menu | FocusedPanel::Tabs => {}
    }
}

fn handle_editor_keys(app: &mut App, ctrl: bool, alt: bool, code: KeyCode) {
    match app.editor.mode {
        EditorMode::Normal => handle_normal_mode(app, ctrl, alt, code),
        EditorMode::Insert => handle_insert_mode(app, ctrl, alt, code),
        EditorMode::Visual | EditorMode::CommandPalette => {}
    }
}

fn handle_normal_mode(app: &mut App, ctrl: bool, _alt: bool, code: KeyCode) {
    match (ctrl, code) {
        (true, KeyCode::Right) => {
            let line = app.editor.cursor.line;
            if let Some(buf) = app.current_buffer() {
                let line_text = buf.line(line).to_string();
                let line_len = buf.line_len(line);
                app.editor.cursor.move_word_forward(&line_text, line_len);
            }
        }
        (true, KeyCode::Left) => {
            let line = app.editor.cursor.line;
            if let Some(buf) = app.current_buffer() {
                let line_text = buf.line(line).to_string();
                app.editor.cursor.move_word_backward(&line_text);
            }
        }
        (false, KeyCode::Left) | (_, KeyCode::Char('h')) => {
            let line = app.editor.cursor.line;
            let line_len = app.current_buffer().map(|b| b.line_len(line)).unwrap_or(0);
            app.editor.cursor.move_left(line_len);
            ensure_cursor_visible(app);
        }
        (false, KeyCode::Right) | (_, KeyCode::Char('l')) => {
            let line = app.editor.cursor.line;
            let line_len = app.current_buffer().map(|b| b.line_len(line)).unwrap_or(0);
            app.editor.cursor.move_right(line_len);
            ensure_cursor_visible(app);
        }
        (_, KeyCode::Up) | (_, KeyCode::Char('k')) => {
            let total = app.current_buffer().map(|b| b.line_count()).unwrap_or(0);
            app.editor.cursor.move_up(total);
            let line = app.editor.cursor.line;
            let line_len = app.current_buffer().map(|b| b.line_len(line)).unwrap_or(0);
            app.editor.cursor.clamp_col(line_len);
            ensure_cursor_visible(app);
        }
        (_, KeyCode::Down) | (_, KeyCode::Char('j')) => {
            let total = app.current_buffer().map(|b| b.line_count()).unwrap_or(0);
            app.editor.cursor.move_down(total);
            let line = app.editor.cursor.line;
            let line_len = app.current_buffer().map(|b| b.line_len(line)).unwrap_or(0);
            app.editor.cursor.clamp_col(line_len);
            ensure_cursor_visible(app);
        }
        (_, KeyCode::Home) => app.editor.cursor.move_home(),
        (_, KeyCode::End) => {
            let line = app.editor.cursor.line;
            let line_len = app.current_buffer().map(|b| b.line_len(line)).unwrap_or(0);
            app.editor.cursor.move_end(line_len);
        }
        (_, KeyCode::PageUp) => {
            let visible = app.editor_view_height().max(1);
            app.editor.cursor.line = app.editor.cursor.line.saturating_sub(visible);
            ensure_cursor_visible(app);
        }
        (_, KeyCode::PageDown) => {
            let total = app.current_buffer().map(|b| b.line_count()).unwrap_or(0);
            let visible = app.editor_view_height().max(1);
            app.editor.cursor.line =
                (app.editor.cursor.line + visible).min(total.saturating_sub(1));
            ensure_cursor_visible(app);
        }
        (_, KeyCode::Char('i')) => app.editor.mode = EditorMode::Insert,
        (_, KeyCode::Char('o')) => app.ui.focused_panel = FocusedPanel::Sidebar,
        (_, KeyCode::Char('d')) => {
            let line = app.editor.cursor.line;
            let mut changed = false;
            if let Some(buf) = app.current_buffer_mut() {
                if buf.line_count() > 0 && line < buf.line_count() {
                    let line_start = buf.content.line_to_char(line);
                    let line_end = if line + 1 < buf.line_count() {
                        buf.content.line_to_char(line + 1)
                    } else {
                        buf.content.len_chars()
                    };
                    buf.content.remove(line_start..line_end);
                    buf.modified = true;
                    buf.parse_tree();
                    changed = true;
                    let total = buf.line_count();
                    if line >= total && total > 0 {
                        app.editor.cursor.line = total - 1;
                    }
                }
            }
            if changed {
                app.refresh_search_matches();
            }
        }
        (_, KeyCode::Char('x')) => {
            let line = app.editor.cursor.line;
            let col = app.editor.cursor.col;
            let mut changed = false;
            if let Some(buf) = app.current_buffer_mut() {
                buf.delete_char(line, col);
                changed = true;
                let line_len = buf.line_len(line);
                if app.editor.cursor.col > line_len {
                    app.editor.cursor.col = line_len;
                }
            }
            if changed {
                app.refresh_search_matches();
            }
        }
        (_, KeyCode::Char('G')) => {
            let (last, line_len) = app
                .current_buffer()
                .map(|b| {
                    let last = b.line_count().saturating_sub(1);
                    (last, b.line_len(last))
                })
                .unwrap_or((0, 0));
            app.editor.cursor.line = last;
            app.editor.cursor.clamp_col(line_len);
            ensure_cursor_visible(app);
        }
        (_, KeyCode::Char('g')) => {
            app.editor.cursor.line = 0;
            app.editor.cursor.col = 0;
            app.editor.scroll_offset = 0;
        }
        (_, KeyCode::Char('n')) => app.jump_to_search_match(true),
        (_, KeyCode::Char('N')) => app.jump_to_search_match(false),
        (_, KeyCode::Esc) => {
            if app.editor.search_active {
                app.clear_search();
            }
        }
        _ => {}
    }
}

fn handle_insert_mode(app: &mut App, _ctrl: bool, _alt: bool, code: KeyCode) {
    match code {
        KeyCode::Esc => {
            app.editor.mode = EditorMode::Normal;
            if app.editor.cursor.col > 0 {
                app.editor.cursor.col -= 1;
                app.editor.cursor.preferred_col = app.editor.cursor.col;
            }
        }
        KeyCode::Enter => {
            let line = app.editor.cursor.line;
            let col = app.editor.cursor.col;

            let (indent, extra) = if let Some(buf) = app.current_buffer() {
                let current_line = buf.line(line).to_string();
                let indent: String = current_line
                    .chars()
                    .take_while(|ch| ch.is_whitespace())
                    .collect();
                let trimmed = current_line.trim();
                let extra = if trimmed.ends_with('{') || trimmed.ends_with(':') {
                    "    "
                } else {
                    ""
                };
                (indent, extra.to_string())
            } else {
                (String::new(), String::new())
            };

            if let Some(buf) = app.current_buffer_mut() {
                buf.insert_newline(line, col);
            }
            app.editor.cursor.line = line + 1;
            app.editor.cursor.col = 0;

            let full_indent = format!("{indent}{extra}");
            if !full_indent.is_empty() {
                let new_line = app.editor.cursor.line;
                let new_col = app.editor.cursor.col;
                if let Some(buf) = app.current_buffer_mut() {
                    buf.insert_str(new_line, new_col, &full_indent);
                }
                app.editor.cursor.col = full_indent.len();
            }
            app.refresh_search_matches();
            app.editor.cursor.preferred_col = app.editor.cursor.col;
            ensure_cursor_visible(app);
        }
        KeyCode::Tab => {
            let line = app.editor.cursor.line;
            let col = app.editor.cursor.col;
            if let Some(buf) = app.current_buffer_mut() {
                buf.insert_str(line, col, "    ");
            }
            app.refresh_search_matches();
            app.editor.cursor.col += 4;
            app.editor.cursor.preferred_col = app.editor.cursor.col;
        }
        KeyCode::Backspace => {
            let line = app.editor.cursor.line;
            let col = app.editor.cursor.col;
            if col > 0 {
                if let Some(buf) = app.current_buffer_mut() {
                    buf.delete_char(line, col - 1);
                }
                app.refresh_search_matches();
                app.editor.cursor.col -= 1;
                app.editor.cursor.preferred_col = app.editor.cursor.col;
            } else if line > 0 {
                let prev_line_len = app.current_buffer().map(|b| b.line_len(line - 1)).unwrap_or(0);
                if let Some(buf) = app.current_buffer_mut() {
                    buf.delete_char(line - 1, prev_line_len);
                }
                app.refresh_search_matches();
                app.editor.cursor.line = line - 1;
                app.editor.cursor.col = prev_line_len;
                app.editor.cursor.preferred_col = app.editor.cursor.col;
            }
            ensure_cursor_visible(app);
        }
        KeyCode::Delete => {
            let line = app.editor.cursor.line;
            let col = app.editor.cursor.col;
            if let Some(buf) = app.current_buffer_mut() {
                buf.delete_char(line, col);
            }
            app.refresh_search_matches();
        }
        KeyCode::Left => {
            let line = app.editor.cursor.line;
            let line_len = app.current_buffer().map(|b| b.line_len(line)).unwrap_or(0);
            app.editor.cursor.move_left(line_len);
        }
        KeyCode::Right => {
            let line = app.editor.cursor.line;
            let line_len = app.current_buffer().map(|b| b.line_len(line)).unwrap_or(0);
            app.editor.cursor.move_right(line_len);
        }
        KeyCode::Up => {
            let total = app.current_buffer().map(|b| b.line_count()).unwrap_or(0);
            app.editor.cursor.move_up(total);
            let line = app.editor.cursor.line;
            let line_len = app.current_buffer().map(|b| b.line_len(line)).unwrap_or(0);
            app.editor.cursor.clamp_col(line_len);
            ensure_cursor_visible(app);
        }
        KeyCode::Down => {
            let total = app.current_buffer().map(|b| b.line_count()).unwrap_or(0);
            app.editor.cursor.move_down(total);
            let line = app.editor.cursor.line;
            let line_len = app.current_buffer().map(|b| b.line_len(line)).unwrap_or(0);
            app.editor.cursor.clamp_col(line_len);
            ensure_cursor_visible(app);
        }
        KeyCode::Home => app.editor.cursor.move_home(),
        KeyCode::End => {
            let line = app.editor.cursor.line;
            let line_len = app.current_buffer().map(|b| b.line_len(line)).unwrap_or(0);
            app.editor.cursor.move_end(line_len);
        }
        KeyCode::PageUp => {
            app.editor.cursor.line = app
                .editor
                .cursor
                .line
                .saturating_sub(app.editor_view_height().max(1));
            ensure_cursor_visible(app);
        }
        KeyCode::PageDown => {
            let total = app.current_buffer().map(|b| b.line_count()).unwrap_or(0);
            app.editor.cursor.line = (app.editor.cursor.line + app.editor_view_height().max(1))
                .min(total.saturating_sub(1));
            ensure_cursor_visible(app);
        }
        KeyCode::Char(ch) => {
            let line = app.editor.cursor.line;
            let col = app.editor.cursor.col;
            let closing = match ch {
                '(' => Some(')'),
                '{' => Some('}'),
                '[' => Some(']'),
                '"' => Some('"'),
                '\'' => Some('\''),
                _ => None,
            };

            if let Some(buf) = app.current_buffer_mut() {
                buf.insert_char(line, col, ch);
            }
            app.refresh_search_matches();
            app.editor.cursor.col = col + 1;
            app.editor.cursor.preferred_col = app.editor.cursor.col;

            if let Some(closing_char) = closing {
                let line2 = app.editor.cursor.line;
                let col2 = app.editor.cursor.col;
                if let Some(buf) = app.current_buffer_mut() {
                    buf.insert_char(line2, col2, closing_char);
                }
                app.refresh_search_matches();
            }
        }
        _ => {}
    }
}

fn handle_sidebar_keys(app: &mut App, code: KeyCode) {
    match code {
        KeyCode::Up => {
            if app.workspace.tree_selection > 0 {
                app.workspace.tree_selection -= 1;
            }
            ensure_tree_visible(app);
        }
        KeyCode::Down => {
            if app.workspace.tree_selection + 1 < app.workspace.file_tree.entries.len() {
                app.workspace.tree_selection += 1;
            }
            ensure_tree_visible(app);
        }
        KeyCode::Enter => {
            let index = app.workspace.tree_selection;
            if index < app.workspace.file_tree.entries.len() {
                let entry = &app.workspace.file_tree.entries[index];
                if entry.is_dir {
                    app.workspace.file_tree.toggle_expand(index);
                } else {
                    app.open_file(entry.path.clone());
                    app.ui.focused_panel = FocusedPanel::Editor;
                }
            }
        }
        KeyCode::Right => {
            let index = app.workspace.tree_selection;
            if index < app.workspace.file_tree.entries.len()
                && app.workspace.file_tree.entries[index].is_dir
                && !app.workspace.file_tree.entries[index].expanded
            {
                app.workspace.file_tree.toggle_expand(index);
            }
        }
        KeyCode::Left => {
            let index = app.workspace.tree_selection;
            if index < app.workspace.file_tree.entries.len()
                && app.workspace.file_tree.entries[index].is_dir
                && app.workspace.file_tree.entries[index].expanded
            {
                app.workspace.file_tree.toggle_expand(index);
            }
        }
        KeyCode::Esc => app.ui.focused_panel = FocusedPanel::Editor,
        _ => {}
    }
}

fn handle_bottom_panel_keys(app: &mut App, code: KeyCode) {
    match code {
        KeyCode::Tab => {
            app.ui.panel_tab = match app.ui.panel_tab {
                PanelTab::Build => PanelTab::Terminal,
                PanelTab::Terminal => PanelTab::Problems,
                PanelTab::Problems => PanelTab::Build,
            };
        }
        KeyCode::Esc => app.ui.focused_panel = FocusedPanel::Editor,
        _ => {}
    }
}

fn handle_menu_keys(app: &mut App, code: KeyCode, events: &EventSender) {
    use crate::ui::menubar;

    let Some(active_menu) = app.ui.menu_state.active_menu else {
        return;
    };

    match code {
        KeyCode::Esc => {
            app.ui.menu_state.close();
            app.ui.focused_panel = FocusedPanel::Editor;
        }
        KeyCode::Left => {
            let current = menubar::menu_index_by_id(active_menu).unwrap_or(0);
            let prev = if current == 0 {
                menubar::menu_count() - 1
            } else {
                current - 1
            };
            if let Some(id) = menubar::menu_id_by_index(prev) {
                app.ui.menu_state.open_menu(id);
            }
        }
        KeyCode::Right => {
            let current = menubar::menu_index_by_id(active_menu).unwrap_or(0);
            let next = (current + 1) % menubar::menu_count();
            if let Some(id) = menubar::menu_id_by_index(next) {
                app.ui.menu_state.open_menu(id);
            }
        }
        KeyCode::Up => {
            app.ui.menu_state.selected_item =
                menubar::prev_item(active_menu, app.ui.menu_state.selected_item);
        }
        KeyCode::Down => {
            app.ui.menu_state.selected_item =
                menubar::next_item(active_menu, app.ui.menu_state.selected_item);
        }
        KeyCode::Enter => {
            if let Some(action) = menubar::action_at(active_menu, app.ui.menu_state.selected_item) {
                app.ui.menu_state.close();
                app.ui.focused_panel = FocusedPanel::Editor;
                dispatch(app, action, events);
            }
        }
        KeyCode::Char(ch) => {
            if let Some(id) = menubar::menu_for_accel(ch) {
                app.ui.menu_state.open_menu(id);
            } else {
                app.ui.menu_state.close();
                app.ui.focused_panel = FocusedPanel::Editor;
            }
        }
        _ => {}
    }
}

fn handle_command_palette(app: &mut App, code: KeyCode, events: &EventSender) {
    match code {
        KeyCode::Esc => {
            app.ui.command_palette = None;
            app.editor.mode = EditorMode::Normal;
        }
        KeyCode::Enter => {
            let action = app
                .ui
                .command_palette
                .as_ref()
                .and_then(|cp| cp.results.get(cp.selected))
                .map(|entry| entry.action.clone());
            if let Some(action) = action {
                app.ui.command_palette = None;
                app.editor.mode = EditorMode::Normal;
                dispatch(app, action, events);
            }
        }
        KeyCode::Up => {
            if let Some(command_palette) = app.ui.command_palette.as_mut() {
                command_palette.move_up();
            }
        }
        KeyCode::Down => {
            if let Some(command_palette) = app.ui.command_palette.as_mut() {
                command_palette.move_down();
            }
        }
        KeyCode::Backspace => {
            if let Some(command_palette) = app.ui.command_palette.as_mut() {
                command_palette.backspace();
            }
            crate::ui::command_pal::refresh_for_app(app);
        }
        KeyCode::Char(ch) => {
            if let Some(command_palette) = app.ui.command_palette.as_mut() {
                command_palette.input(ch);
            }
            crate::ui::command_pal::refresh_for_app(app);
        }
        _ => {}
    }
}

fn handle_popup(app: &mut App, code: KeyCode, events: &EventSender) {
    let popup = app.ui.popup.take();
    match popup {
        Some(crate::ui::popup::Popup::Message { .. }) => match code {
            KeyCode::Enter | KeyCode::Esc => {}
            _ => {
                app.ui.popup = popup;
                return;
            }
        },
        Some(crate::ui::popup::Popup::Confirm { ref action, .. }) => match code {
            KeyCode::Char('y') | KeyCode::Char('Y') => execute_confirm_action(app, action.clone()),
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {}
            _ => {
                app.ui.popup = popup;
                return;
            }
        },
        Some(crate::ui::popup::Popup::GotoLine { input }) => match code {
            KeyCode::Esc => {}
            KeyCode::Enter => {
                if let Ok(line) = input.parse::<usize>() {
                    if line > 0 {
                        app.editor.cursor.line = line.saturating_sub(1);
                        app.editor.cursor.col = 0;
                        ensure_cursor_visible(app);
                    }
                }
            }
            KeyCode::Backspace => {
                let mut next_input = input;
                next_input.pop();
                app.ui.popup = Some(crate::ui::popup::Popup::GotoLine { input: next_input });
                return;
            }
            KeyCode::Char(ch) if ch.is_ascii_digit() => {
                let mut next_input = input;
                next_input.push(ch);
                app.ui.popup = Some(crate::ui::popup::Popup::GotoLine { input: next_input });
                return;
            }
            _ => {
                app.ui.popup = Some(crate::ui::popup::Popup::GotoLine { input });
                return;
            }
        },
        Some(crate::ui::popup::Popup::Search { input }) => match code {
            KeyCode::Esc => {}
            KeyCode::Enter => {
                app.set_search_query(input);
            }
            KeyCode::Backspace => {
                let mut next_input = input;
                next_input.pop();
                app.ui.popup = Some(crate::ui::popup::Popup::Search { input: next_input });
                return;
            }
            KeyCode::Char(ch) => {
                let mut next_input = input;
                next_input.push(ch);
                app.ui.popup = Some(crate::ui::popup::Popup::Search { input: next_input });
                return;
            }
            _ => {
                app.ui.popup = Some(crate::ui::popup::Popup::Search { input });
                return;
            }
        },
        Some(crate::ui::popup::Popup::OpenPath { input }) => match code {
            KeyCode::Esc => {}
            KeyCode::Enter => {
                let path = std::path::PathBuf::from(&input);
                if path.is_dir() {
                    app.set_project_dir(path);
                } else if path.is_file() {
                    let parent = path.parent().map(|dir| dir.to_path_buf());
                    app.open_file(path);
                    if let Some(dir) = parent {
                        app.set_project_dir(dir);
                    }
                } else {
                    app.ui.popup = Some(crate::ui::popup::Popup::Message {
                        title: "Error".to_string(),
                        message: format!("Path not found: {input}"),
                    });
                    return;
                }
            }
            KeyCode::Backspace => {
                let mut next_input = input;
                next_input.pop();
                app.ui.popup = Some(crate::ui::popup::Popup::OpenPath { input: next_input });
                return;
            }
            KeyCode::Char(ch) => {
                let mut next_input = input;
                next_input.push(ch);
                app.ui.popup = Some(crate::ui::popup::Popup::OpenPath { input: next_input });
                return;
            }
            _ => {
                app.ui.popup = Some(crate::ui::popup::Popup::OpenPath { input });
                return;
            }
        },
        Some(crate::ui::popup::Popup::KeymapReference { scroll }) => match code {
            KeyCode::Char('j') | KeyCode::Down => {
                let next = scroll.saturating_add(1).min(crate::ui::popup::keymap_max_scroll());
                app.ui.popup = Some(crate::ui::popup::Popup::KeymapReference { scroll: next });
                return;
            }
            KeyCode::Char('k') | KeyCode::Up => {
                let prev = scroll.saturating_sub(1);
                app.ui.popup = Some(crate::ui::popup::Popup::KeymapReference { scroll: prev });
                return;
            }
            KeyCode::Enter | KeyCode::Esc => {}
            _ => {
                app.ui.popup = Some(crate::ui::popup::Popup::KeymapReference { scroll });
                return;
            }
        },
        Some(crate::ui::popup::Popup::RecentProjects {
            paths,
            selected,
            scroll,
        }) => {
            let count = paths.len();
            match code {
                KeyCode::Esc => {}
                KeyCode::Char('j') | KeyCode::Down => {
                    let next = selected.saturating_add(1).min(count.saturating_sub(1));
                    let visible = 13usize; // height 16 minus borders/footer
                    let mut new_scroll = scroll;
                    if next >= scroll + visible {
                        new_scroll = next.saturating_sub(visible).saturating_add(1);
                    }
                    app.ui.popup = Some(crate::ui::popup::Popup::RecentProjects {
                        paths,
                        selected: next,
                        scroll: new_scroll,
                    });
                    return;
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    let prev = selected.saturating_sub(1);
                    let mut new_scroll = scroll;
                    if prev < scroll {
                        new_scroll = prev;
                    }
                    app.ui.popup = Some(crate::ui::popup::Popup::RecentProjects {
                        paths,
                        selected: prev,
                        scroll: new_scroll,
                    });
                    return;
                }
                KeyCode::Enter => {
                    if selected < app.recent_projects.len() {
                        let path = app.recent_projects[selected].clone();
                        app.editor.buffers.clear();
                        app.editor.active_buffer = 0;
                        app.editor.cursor = crate::editor::cursor::Cursor::default();
                        app.editor.scroll_offset = 0;
                        app.set_project_dir(path);
                    }
                }
                KeyCode::Delete | KeyCode::Backspace => {
                    if selected < app.recent_projects.len() {
                        app.recent_projects.remove(selected);
                        crate::recent::save(&app.recent_projects);
                        if app.recent_projects.is_empty() {
                            // popup closes (no re-assign)
                        } else {
                            let new_sel = selected.min(app.recent_projects.len().saturating_sub(1));
                            let new_paths: Vec<String> = app
                                .recent_projects
                                .iter()
                                .map(|p| p.to_string_lossy().into_owned())
                                .collect();
                            let new_scroll = scroll.min(new_paths.len().saturating_sub(1));
                            app.ui.popup = Some(crate::ui::popup::Popup::RecentProjects {
                                paths: new_paths,
                                selected: new_sel,
                                scroll: new_scroll,
                            });
                            return;
                        }
                    }
                }
                _ => {
                    app.ui.popup = Some(crate::ui::popup::Popup::RecentProjects {
                        paths,
                        selected,
                        scroll,
                    });
                    return;
                }
            }
        }
        None => {}
    }

    let _ = events;
}

fn execute_confirm_action(app: &mut App, action: crate::ui::popup::ConfirmAction) {
    match action {
        crate::ui::popup::ConfirmAction::CloseTab(index) => app.force_close_tab(index),
    }
}

fn ensure_cursor_visible(app: &mut App) {
    app.reveal_cursor();
}

fn ensure_tree_visible(app: &mut App) {
    let visible_height = app.tree_view_height().max(1);
    let selection = app.workspace.tree_selection;
    let scroll = app.workspace.tree_scroll as usize;

    if selection < scroll {
        app.workspace.tree_scroll = selection as u16;
    } else if selection >= scroll + visible_height {
        app.workspace.tree_scroll = selection
            .saturating_sub(visible_height)
            .saturating_add(app.config.layout.scroll_margin)
            as u16;
    }
}

fn handle_mouse(app: &mut App, mouse: &MouseEvent, events: &EventSender) {
    let col = mouse.column;
    let row = mouse.row;

    match mouse.kind {
        MouseEventKind::Down(crossterm::event::MouseButton::Left) => {
            handle_mouse_click(app, col, row, events);
        }
        MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
            handle_scroll(app, col, mouse.kind);
        }
        _ => {}
    }
}

fn handle_scroll(app: &mut App, col: u16, kind: MouseEventKind) {
    let scroll_lines: usize = 3;

    if app.ui.sidebar_visible && col < app.sidebar_width() {
        let max = app.workspace.file_tree.entries.len().saturating_sub(1);
        match kind {
            MouseEventKind::ScrollUp => {
                app.workspace.tree_selection = app.workspace.tree_selection.saturating_sub(scroll_lines);
            }
            MouseEventKind::ScrollDown => {
                app.workspace.tree_selection = (app.workspace.tree_selection + scroll_lines).min(max);
            }
            _ => {}
        }
        ensure_tree_visible(app);
        return;
    }

    match kind {
        MouseEventKind::ScrollUp => {
            app.editor.cursor.line = app.editor.cursor.line.saturating_sub(scroll_lines);
        }
        MouseEventKind::ScrollDown => {
            let total = app.current_buffer().map(|b| b.line_count()).unwrap_or(0);
            app.editor.cursor.line = (app.editor.cursor.line + scroll_lines).min(total.saturating_sub(1));
        }
        _ => {}
    }
    let line = app.editor.cursor.line;
    let line_len = app.current_buffer().map(|b| b.line_len(line)).unwrap_or(0);
    app.editor.cursor.clamp_col(line_len);
    ensure_cursor_visible(app);
}

fn handle_mouse_click(app: &mut App, col: u16, row: u16, events: &EventSender) {
    if row == 0 {
        handle_menubar_click(app, col);
        return;
    }

    if app.ui.menu_state.is_open() {
        if let Some(active_menu) = app.ui.menu_state.active_menu {
            let dropdown = crate::ui::menubar::dropdown_rect(
                ratatui::layout::Rect::new(0, 0, app.ui.screen_width, app.ui.screen_height),
                active_menu,
                app.config.layout.dropdown_width,
            );

            if col >= dropdown.x
                && col < dropdown.x + dropdown.width
                && row >= dropdown.y
                && row < dropdown.y + dropdown.height
            {
                if row > dropdown.y {
                    let visual_row = row - dropdown.y - 1;
                    if let Some(item_index) =
                        crate::ui::menubar::hit_test_dropdown(active_menu, visual_row)
                    {
                        if let Some(action) = crate::ui::menubar::action_at(active_menu, item_index)
                        {
                            app.ui.menu_state.close();
                            app.ui.focused_panel = FocusedPanel::Editor;
                            dispatch(app, action, events);
                            return;
                        }
                    }
                }
                return;
            }

            app.ui.menu_state.close();
            app.ui.focused_panel = FocusedPanel::Editor;
            return;
        }
    }

    if app.ui.sidebar_visible && col < app.sidebar_width() {
        handle_sidebar_click(app, row);
        return;
    }

    if row == 1 && col >= app.sidebar_width() {
        if let Some(tab_index) = hit_test_tab_close(app, col - app.sidebar_width()) {
            app.close_tab_at(tab_index);
            return;
        }
        if let Some(tab_index) = hit_test_tab(app, col - app.sidebar_width()) {
            if tab_index < app.editor.buffers.len() {
                app.editor.active_buffer = tab_index;
                app.editor.cursor = crate::editor::cursor::Cursor::default();
                app.editor.scroll_offset = 0;
            }
        }
    }
}

fn handle_menubar_click(app: &mut App, col: u16) {
    if let Some(menu_id) = crate::ui::menubar::hit_test_menu(col) {
        if app.ui.menu_state.is_open() && app.ui.menu_state.active_menu == Some(menu_id) {
            app.ui.menu_state.close();
            app.ui.focused_panel = FocusedPanel::Editor;
        } else {
            app.ui.menu_state.open_menu(menu_id);
            app.ui.focused_panel = FocusedPanel::Menu;
        }
    } else if app.ui.menu_state.is_open() {
        app.ui.menu_state.close();
        app.ui.focused_panel = FocusedPanel::Editor;
    }
}

fn handle_sidebar_click(app: &mut App, screen_row: u16) {
    let internal_row = screen_row - 1;
    if internal_row == 0 {
        return;
    }

    let entry_index = app.workspace.tree_scroll as usize + (internal_row - 1) as usize;
    if entry_index >= app.workspace.file_tree.entries.len() {
        return;
    }

    app.workspace.tree_selection = entry_index;
    app.ui.focused_panel = FocusedPanel::Sidebar;

    let entry = &app.workspace.file_tree.entries[entry_index];
    if entry.is_dir {
        app.workspace.file_tree.toggle_expand(entry_index);
    } else {
        app.open_file(entry.path.clone());
        app.ui.focused_panel = FocusedPanel::Editor;
    }
    ensure_tree_visible(app);
}

fn hit_test_tab_close(app: &App, local_col: u16) -> Option<usize> {
    let mut x: u16 = 0;
    for (index, buf) in app.editor.buffers.iter().enumerate() {
        let name = buf.filename();
        let tab_width = if buf.modified {
            name.len() as u16 + 5
        } else {
            name.len() as u16 + 4
        };
        let close_col = x + tab_width - 2;
        if local_col >= close_col.saturating_sub(1) && local_col <= close_col + 1 {
            return Some(index);
        }
        x += tab_width;
        if index + 1 < app.editor.buffers.len() {
            x += 1;
        }
    }
    None
}

fn hit_test_tab(app: &App, local_col: u16) -> Option<usize> {
    let mut x: u16 = 0;
    for (index, buf) in app.editor.buffers.iter().enumerate() {
        let name = buf.filename();
        let tab_width = if buf.modified {
            name.len() as u16 + 5
        } else {
            name.len() as u16 + 4
        };
        if local_col >= x && local_col < x + tab_width {
            return Some(index);
        }
        x += tab_width;
        if index + 1 < app.editor.buffers.len() {
            x += 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::buffer::Buffer;
    use std::path::PathBuf;

    fn make_buffer(name: &str, modified: bool) -> Buffer {
        let mut buf = Buffer::new();
        buf.path = Some(PathBuf::from(name));
        buf.modified = modified;
        buf
    }

    fn make_app(names_with_mod: &[(&str, bool)]) -> App {
        let mut app = App::new();
        for (name, modified) in names_with_mod {
            app.editor.buffers.push(make_buffer(name, *modified));
        }
        app
    }

    #[test]
    fn test_close_single_tab_on_x() {
        let app = make_app(&[("Main.java", false)]);
        assert_eq!(hit_test_tab_close(&app, 11), Some(0));
    }

    #[test]
    fn test_close_single_tab_tolerance() {
        let app = make_app(&[("Main.java", false)]);
        assert_eq!(hit_test_tab_close(&app, 10), Some(0));
        assert_eq!(hit_test_tab_close(&app, 12), Some(0));
    }

    #[test]
    fn test_close_single_tab_on_label_returns_none() {
        let app = make_app(&[("Main.java", false)]);
        assert_eq!(hit_test_tab_close(&app, 0), None);
        assert_eq!(hit_test_tab_close(&app, 5), None);
        assert_eq!(hit_test_tab_close(&app, 9), None);
    }

    #[test]
    fn test_close_second_tab() {
        let app = make_app(&[("A.java", false), ("B.java", false)]);
        assert_eq!(hit_test_tab_close(&app, 19), Some(1));
        assert_eq!(hit_test_tab_close(&app, 18), Some(1));
        assert_eq!(hit_test_tab_close(&app, 20), Some(1));
    }

    #[test]
    fn test_close_modified_tab_wider() {
        let app = make_app(&[("Main.java", true)]);
        assert_eq!(hit_test_tab_close(&app, 12), Some(0));
        assert_eq!(hit_test_tab_close(&app, 11), Some(0));
        assert_eq!(hit_test_tab_close(&app, 13), Some(0));
    }

    #[test]
    fn test_close_past_all_tabs_returns_none() {
        let app = make_app(&[("A.java", false)]);
        assert_eq!(hit_test_tab_close(&app, 20), None);
    }

    #[test]
    fn test_close_on_separator_returns_none() {
        let app = make_app(&[("A.java", false), ("B.java", false)]);
        assert_eq!(hit_test_tab_close(&app, 10), None);
    }

    #[test]
    fn test_close_empty_buffers_returns_none() {
        let app = App::new();
        assert_eq!(hit_test_tab_close(&app, 0), None);
    }

    #[test]
    fn test_tab_click_first_tab_label() {
        let app = make_app(&[("A.java", false), ("B.java", false)]);
        assert_eq!(hit_test_tab(&app, 0), Some(0));
        assert_eq!(hit_test_tab(&app, 4), Some(0));
        assert_eq!(hit_test_tab(&app, 9), Some(0));
    }

    #[test]
    fn test_tab_click_second_tab_label() {
        let app = make_app(&[("A.java", false), ("B.java", false)]);
        assert_eq!(hit_test_tab(&app, 11), Some(1));
        assert_eq!(hit_test_tab(&app, 15), Some(1));
    }

    #[test]
    fn test_tab_click_on_separator_returns_none() {
        let app = make_app(&[("A.java", false), ("B.java", false)]);
        assert_eq!(hit_test_tab(&app, 10), None);
    }

    #[test]
    fn test_tab_click_past_end_returns_none() {
        let app = make_app(&[("A.java", false)]);
        assert_eq!(hit_test_tab(&app, 15), None);
    }

    #[test]
    fn test_tab_click_empty_buffers_returns_none() {
        let app = App::new();
        assert_eq!(hit_test_tab(&app, 0), None);
    }
}
