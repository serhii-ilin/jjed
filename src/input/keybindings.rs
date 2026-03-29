use crossterm::event::{KeyCode, KeyModifiers, MouseEvent, MouseEventKind};

use crate::actions::{dispatch, Action};
use crate::app::{App, EditorMode, FocusedPanel, PanelTab, ResizeTarget};
use crate::event::{AppEvent, EventSender, JobResult};

pub fn handle_event(app: &mut App, event: &AppEvent, events: &EventSender) {
    match event {
        AppEvent::Key(key) => handle_key(app, key.modifiers, key.code, events),
        AppEvent::Mouse(mouse) => handle_mouse(app, mouse, events),
        AppEvent::Resize(width, height) => {
            app.set_screen_size(*width, *height);
            if app.ui.panel_visible && app.ui.panel_tab == PanelTab::Terminal {
                let _ = app.ensure_terminal(events);
            }
        }
        AppEvent::JobFinished(result) => handle_job_finished(app, result),
        AppEvent::DebugMessage(msg) => handle_debug_message(app, msg),
        AppEvent::TerminalOutput(bytes) => app.terminal.apply_output(bytes),
        AppEvent::TerminalExit(message) => app.terminal.handle_exit(message.clone()),
        AppEvent::InputError(err) => {
            app.ui.running = false;
            app.debug
                .output
                .push_str(&format!("Input error: {}\n", err));
        }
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
    if app.ui.panel_tab == PanelTab::Build {
        app.scroll_active_panel_to_end();
    }
    app.jobs.active = None;
}

fn handle_debug_message(app: &mut App, msg: &crate::debug::protocol::DapMessage) {
    if msg.msg_type == "event" {
        if let Some(event_name) = &msg.event {
            match event_name.as_str() {
                "stopped" => {
                    if let Some(body) = &msg.body {
                        let (status, thread_id) = crate::debug::client::parse_stopped_event(body);
                        app.debug.status = status;
                        app.debug.active_thread_id = thread_id;
                        app.debug.stack_frames.clear();
                        app.debug.variables.clear();
                        app.debug.current_file = None;
                        app.debug.current_line = None;
                        if let (Some(tx), Some(thread_id)) = (&app.debug.worker_tx, thread_id) {
                            let _ = tx.send(crate::debug::state::DebugWorkerCommand::StackTrace(
                                thread_id,
                            ));
                        }
                    }
                }
                "continued" => {
                    app.debug.current_line = None;
                    app.debug.current_file = None;
                    app.debug.stack_frames.clear();
                    app.debug.variables.clear();
                }
                "terminated" | "exited" => {
                    app.debug.status = crate::debug::state::DebugStatus::Terminated;
                    app.debug.active = false;
                    app.debug.output.push_str("Debug session ended.\n");
                }
                "output" => {
                    if let Some(body) = &msg.body {
                        if let Some(text) = body.get("output").and_then(|v| v.as_str()) {
                            app.debug.output.push_str(text);
                        }
                    }
                }
                _ => {}
            }
        }
    } else if msg.msg_type == "response" {
        if let Some(command) = &msg.command {
            match command.as_str() {
                "stackTrace" => {
                    if let Some(body) = &msg.body {
                        app.debug.stack_frames = crate::debug::client::parse_stack_frames(body);
                        if let Some(frame) = app.debug.stack_frames.first() {
                            app.debug.current_line = Some(frame.line);
                            app.debug.current_file = frame.file.clone();
                            if let Some(tx) = &app.debug.worker_tx {
                                let _ = tx.send(crate::debug::state::DebugWorkerCommand::Scopes(
                                    frame.id,
                                ));
                            }
                        }
                    }
                }
                "scopes" => {
                    if let Some(body) = &msg.body {
                        if let Some(reference) =
                            crate::debug::client::parse_scope_variables_reference(body)
                        {
                            if let Some(tx) = &app.debug.worker_tx {
                                let _ = tx.send(
                                    crate::debug::state::DebugWorkerCommand::Variables(reference),
                                );
                            }
                        }
                    }
                }
                "variables" => {
                    if let Some(body) = &msg.body {
                        app.debug.variables = crate::debug::client::parse_variables(body);
                    }
                }
                _ => {}
            }
        }
    }

    if msg.success == Some(false) {
        if let Some(command) = &msg.command {
            app.debug.last_error = Some(format!("Debug request failed: {}", command));
        }
    }
}

fn handle_key(app: &mut App, mods: KeyModifiers, code: KeyCode, events: &EventSender) {
    if app.ui.command_palette.is_some() {
        handle_command_palette(app, code, events);
        return;
    }
    if app.ui.popup.is_some() {
        handle_popup(app, mods, code, events);
        return;
    }
    if app.ui.menu_state.is_open() {
        handle_menu_keys(app, code, events);
        return;
    }

    if handle_global_shortcut(app, mods, code, events) {
        return;
    }

    if handle_resize_shortcut(app, mods, code) {
        return;
    }

    let ctrl = mods.contains(KeyModifiers::CONTROL);
    let alt = mods.contains(KeyModifiers::ALT);

    match app.ui.focused_panel {
        FocusedPanel::Editor => handle_editor_keys(app, ctrl, alt, code),
        FocusedPanel::Sidebar => handle_sidebar_keys(app, code),
        FocusedPanel::BottomPanel if app.ui.panel_tab == PanelTab::Terminal => {
            let _ = handle_terminal_key(app, mods, code, events);
        }
        FocusedPanel::BottomPanel => handle_bottom_panel_keys(app, code, events),
        FocusedPanel::RightPanel => handle_right_panel_keys(app, code, events),
        FocusedPanel::Menu | FocusedPanel::Tabs => {}
    }
}

fn handle_global_shortcut(
    app: &mut App,
    mods: KeyModifiers,
    code: KeyCode,
    events: &EventSender,
) -> bool {
    let primary = primary_modifier_active(mods);
    let ctrl = mods.contains(KeyModifiers::CONTROL);
    let alt = mods.contains(KeyModifiers::ALT);
    let shift = mods.contains(KeyModifiers::SHIFT);
    let shifted_char = shift || keycode_is_uppercase(code);

    if primary && keycode_matches_char(code, 'p') {
        dispatch(app, Action::OpenCommandPaletteCommands, events);
        return true;
    }
    if primary && keycode_matches_char(code, 'n') {
        dispatch(app, Action::OpenCommandPaletteFiles, events);
        return true;
    }
    if primary && shifted_char && keycode_matches_char(code, 'o') {
        dispatch(app, Action::OpenCommandPaletteClasses, events);
        return true;
    }
    if primary && shifted_char && keycode_matches_char(code, 'm') {
        dispatch(app, Action::OpenCommandPaletteMembers, events);
        return true;
    }
    if primary && shifted_char && keycode_matches_char(code, 'g') {
        dispatch(app, Action::OpenLazyGit, events);
        return true;
    }
    if primary && shifted_char && keycode_matches_char(code, 's') {
        dispatch(app, Action::SaveCurrent, events);
        return true;
    }
    if primary && keycode_matches_char(code, 'q') {
        dispatch(app, Action::Quit, events);
        return true;
    }
    if primary && keycode_matches_char(code, 'c') {
        dispatch(app, Action::CopyLine, events);
        return true;
    }
    if primary && keycode_matches_char(code, 'x') {
        dispatch(app, Action::CutLine, events);
        return true;
    }
    if primary && keycode_matches_char(code, 'v') {
        dispatch(app, Action::Paste, events);
        return true;
    }
    if primary && shifted_char && keycode_matches_char(code, 'z') {
        dispatch(app, Action::Redo, events);
        return true;
    }
    if primary && keycode_matches_char(code, 'z') {
        dispatch(app, Action::Undo, events);
        return true;
    }
    if primary && keycode_matches_char(code, 'y') {
        dispatch(app, Action::Redo, events);
        return true;
    }
    if primary && keycode_matches_char(code, 'h') {
        dispatch(app, Action::ShowReplace, events);
        return true;
    }
    if primary && keycode_matches_char(code, 's') {
        dispatch(app, Action::SaveCurrent, events);
        return true;
    }
    if primary && keycode_matches_char(code, 'w') {
        dispatch(app, Action::CloseCurrentTab, events);
        return true;
    }
    if primary && keycode_matches_char(code, 'g') {
        dispatch(app, Action::ShowGotoLine, events);
        return true;
    }
    if primary && keycode_matches_char(code, 'f') {
        dispatch(app, Action::ShowSearch, events);
        return true;
    }
    if primary && !alt && !shifted_char && keycode_matches_char(code, 'o') {
        dispatch(app, Action::FocusSidebar, events);
        return true;
    }
    if primary && !shifted_char && keycode_matches_char(code, 'b') {
        dispatch(
            app,
            Action::ShowMessage {
                title: "Not Implemented",
                message: "Go to Definition is not yet implemented.",
            },
            events,
        );
        return true;
    }
    if alt && matches!(code, KeyCode::F(7)) {
        dispatch(
            app,
            Action::ShowMessage {
                title: "Not Implemented",
                message: "Find Usages is not yet implemented.",
            },
            events,
        );
        return true;
    }

    match (primary, ctrl, alt, shift, code) {
        (_, _, true, _, KeyCode::Char('1')) => {
            dispatch(app, Action::ToggleSidebar, events);
            true
        }
        (_, _, true, _, KeyCode::Char('2')) => {
            app.ui.focused_panel = FocusedPanel::Editor;
            true
        }
        (_, _, true, _, KeyCode::Char('3')) => {
            app.ui.right_panel_visible = !app.ui.right_panel_visible;
            true
        }
        (_, _, true, _, KeyCode::Char('4')) => {
            dispatch(app, Action::ToggleBottomPanel, events);
            true
        }
        (false, _, true, false, KeyCode::Char(ch)) => {
            if let Some(menu_id) = crate::ui::menubar::menu_for_accel(ch) {
                app.ui.menu_state.open_menu(menu_id);
                app.ui.focused_panel = FocusedPanel::Menu;
                true
            } else {
                false
            }
        }
        (_, _, _, _, KeyCode::F(6)) => {
            app.ui.focused_panel = match app.ui.focused_panel {
                FocusedPanel::Editor => {
                    if app.ui.sidebar_visible {
                        FocusedPanel::Sidebar
                    } else if app.ui.right_panel_visible {
                        FocusedPanel::RightPanel
                    } else if app.ui.panel_visible {
                        FocusedPanel::BottomPanel
                    } else {
                        FocusedPanel::Editor
                    }
                }
                FocusedPanel::Sidebar => {
                    if app.ui.right_panel_visible {
                        FocusedPanel::RightPanel
                    } else if app.ui.panel_visible {
                        FocusedPanel::BottomPanel
                    } else {
                        FocusedPanel::Editor
                    }
                }
                FocusedPanel::RightPanel => {
                    if app.ui.panel_visible {
                        FocusedPanel::BottomPanel
                    } else {
                        FocusedPanel::Editor
                    }
                }
                FocusedPanel::BottomPanel => FocusedPanel::Editor,
                FocusedPanel::Menu | FocusedPanel::Tabs => FocusedPanel::Editor,
            };
            true
        }
        (_, true, _, _, KeyCode::F(2)) => {
            dispatch(app, Action::DebugStop, events);
            true
        }
        (_, true, _, _, KeyCode::F(9)) => {
            dispatch(app, Action::BuildProject, events);
            true
        }
        (_, _, _, _, KeyCode::F(7)) => {
            dispatch(app, Action::DebugStepInto, events);
            true
        }
        (_, _, _, false, KeyCode::F(8)) if ctrl => {
            dispatch(app, Action::ToggleBreakpoint, events);
            true
        }
        (_, _, _, false, KeyCode::F(8)) => {
            dispatch(app, Action::DebugStepOver, events);
            true
        }
        (_, _, _, false, KeyCode::F(9)) => {
            dispatch(app, Action::BuildProject, events);
            true
        }
        (_, _, _, true, KeyCode::F(9)) => {
            dispatch(app, Action::DebugStart, events);
            true
        }
        (_, _, _, true, KeyCode::F(10)) => {
            dispatch(app, Action::RunProject, events);
            true
        }
        (_, _, _, false, KeyCode::F(10)) => {
            if app.ui.focused_panel == FocusedPanel::Menu && !app.ui.menu_state.is_open() {
                if let Some(id) = crate::ui::menubar::menu_id_by_index(0) {
                    app.ui.menu_state.open_menu(id);
                }
            } else if app.ui.focused_panel == FocusedPanel::Menu {
                app.ui.menu_state.close();
                app.ui.focused_panel = FocusedPanel::Editor;
            } else {
                app.ui.focused_panel = FocusedPanel::Menu;
                if let Some(id) = crate::ui::menubar::menu_id_by_index(0) {
                    app.ui.menu_state.open_menu(id);
                }
            }
            true
        }
        (true, _, _, _, KeyCode::Tab) => {
            app.next_tab();
            true
        }
        _ => false,
    }
}

fn primary_modifier_active(mods: KeyModifiers) -> bool {
    mods.contains(KeyModifiers::CONTROL)
        || (cfg!(target_os = "macos") && mods.contains(KeyModifiers::SUPER))
}

fn handle_resize_shortcut(app: &mut App, mods: KeyModifiers, code: KeyCode) -> bool {
    let alt = mods.contains(KeyModifiers::ALT);
    let shift = mods.contains(KeyModifiers::SHIFT);
    if !alt || !shift {
        return false;
    }

    match (app.ui.focused_panel, code) {
        (FocusedPanel::Sidebar, KeyCode::Left) => {
            app.set_sidebar_width(app.sidebar_width().saturating_sub(2));
            true
        }
        (FocusedPanel::Sidebar, KeyCode::Right) => {
            app.set_sidebar_width(app.sidebar_width().saturating_add(2));
            true
        }
        (FocusedPanel::RightPanel, KeyCode::Left) => {
            app.set_right_panel_width(app.right_panel_width().saturating_sub(2));
            true
        }
        (FocusedPanel::RightPanel, KeyCode::Right) => {
            app.set_right_panel_width(app.right_panel_width().saturating_add(2));
            true
        }
        (FocusedPanel::BottomPanel, KeyCode::Down) => {
            app.set_panel_height(app.panel_height().saturating_sub(1));
            true
        }
        (FocusedPanel::BottomPanel, KeyCode::Up) => {
            app.set_panel_height(app.panel_height().saturating_add(1));
            true
        }
        _ => false,
    }
}

fn keycode_matches_char(code: KeyCode, expected: char) -> bool {
    match code {
        KeyCode::Char(actual) => actual.eq_ignore_ascii_case(&expected),
        _ => false,
    }
}

fn keycode_is_uppercase(code: KeyCode) -> bool {
    matches!(code, KeyCode::Char(ch) if ch.is_ascii_uppercase())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TerminalKeyResult {
    ForwardedToPty,
    HandledByUi,
    Unsupported,
}

fn handle_terminal_key(
    app: &mut App,
    mods: KeyModifiers,
    code: KeyCode,
    events: &EventSender,
) -> TerminalKeyResult {
    let alt = mods.contains(KeyModifiers::ALT);

    if alt && matches!(code, KeyCode::Left | KeyCode::Char('h')) {
        cycle_panel_tab(app, false, Some(events));
        return TerminalKeyResult::HandledByUi;
    }

    if alt && matches!(code, KeyCode::Right | KeyCode::Char('l')) {
        cycle_panel_tab(app, true, Some(events));
        return TerminalKeyResult::HandledByUi;
    }

    if let Some(bytes) = crate::terminal::encode_key(mods, code) {
        if app.terminal.send_input(bytes) {
            return TerminalKeyResult::ForwardedToPty;
        }
    }

    TerminalKeyResult::Unsupported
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
                let prev_line_len = app
                    .current_buffer()
                    .map(|b| b.line_len(line - 1))
                    .unwrap_or(0);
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

fn handle_bottom_panel_keys(app: &mut App, code: KeyCode, events: &EventSender) {
    match code {
        KeyCode::Tab | KeyCode::Right | KeyCode::Char('l') => {
            cycle_panel_tab(app, true, Some(events))
        }
        KeyCode::BackTab | KeyCode::Left | KeyCode::Char('h') => {
            cycle_panel_tab(app, false, Some(events))
        }
        KeyCode::Up | KeyCode::Char('k') if app.ui.panel_tab != PanelTab::Terminal => {
            app.scroll_active_panel_by(-1)
        }
        KeyCode::Down | KeyCode::Char('j') if app.ui.panel_tab != PanelTab::Terminal => {
            app.scroll_active_panel_by(1)
        }
        KeyCode::PageUp if app.ui.panel_tab != PanelTab::Terminal => {
            app.scroll_active_panel_by(-(app.panel_content_height().max(1) as isize))
        }
        KeyCode::PageDown if app.ui.panel_tab != PanelTab::Terminal => {
            app.scroll_active_panel_by(app.panel_content_height().max(1) as isize)
        }
        KeyCode::Home if app.ui.panel_tab != PanelTab::Terminal => {
            app.scroll_active_panel_to_start()
        }
        KeyCode::End if app.ui.panel_tab != PanelTab::Terminal => app.scroll_active_panel_to_end(),
        KeyCode::Esc => app.ui.focused_panel = FocusedPanel::Editor,
        _ => {}
    }
}

fn cycle_panel_tab(app: &mut App, forward: bool, events: Option<&EventSender>) {
    app.ui.panel_tab = match (app.ui.panel_tab, forward) {
        (PanelTab::Build, true) => PanelTab::Terminal,
        (PanelTab::Terminal, true) => PanelTab::Problems,
        (PanelTab::Problems, true) => PanelTab::Debug,
        (PanelTab::Debug, true) => PanelTab::Build,
        (PanelTab::Build, false) => PanelTab::Debug,
        (PanelTab::Terminal, false) => PanelTab::Build,
        (PanelTab::Problems, false) => PanelTab::Terminal,
        (PanelTab::Debug, false) => PanelTab::Problems,
    };
    if app.ui.panel_tab == PanelTab::Terminal {
        if let Some(events) = events {
            let _ = app.ensure_terminal(events);
        }
    }
}

fn handle_right_panel_keys(app: &mut App, code: KeyCode, events: &EventSender) {
    match code {
        KeyCode::Up | KeyCode::Char('k') => move_goal_selection(app, -1),
        KeyCode::Down | KeyCode::Char('j') => move_goal_selection(app, 1),
        KeyCode::Home => set_goal_selection(app, 0),
        KeyCode::End => {
            let last = app.ui.goals.goals.len().saturating_sub(1);
            set_goal_selection(app, last);
        }
        KeyCode::PageUp => move_goal_selection(app, -(right_panel_goal_page_size(app) as isize)),
        KeyCode::PageDown => move_goal_selection(app, right_panel_goal_page_size(app) as isize),
        KeyCode::Enter => {
            if let Some(goal) = app.ui.goals.goals.get(app.ui.goals.selected) {
                let command = goal.command.clone();
                run_goal_command(app, &command, events);
            }
        }
        KeyCode::Esc => app.ui.focused_panel = FocusedPanel::Editor,
        _ => {}
    }
}

fn run_goal_command(app: &mut App, command: &str, events: &EventSender) {
    let Some(project) = app.workspace.project.clone() else {
        return;
    };

    app.ui.panel_visible = true;
    app.ui.panel_tab = PanelTab::Build;
    app.jobs.active = Some(crate::event::JobKind::Build);
    app.jobs.build_output = format!("Running: {}\n\n", command);
    app.jobs.problems.clear();
    app.scroll_active_panel_to_end();

    let dir = project.root_dir.clone();
    let parts: Vec<&str> = command.split_whitespace().collect();
    let (program, args) = match parts.split_first() {
        Some((prog, args)) => (*prog, args.to_vec()),
        None => return,
    };

    let program = program.to_string();
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    let build_system = project.build_system;
    let sender = events.clone();

    std::thread::spawn(move || {
        let mut cmd = std::process::Command::new(&program);
        for arg in &args {
            cmd.arg(arg);
        }
        cmd.current_dir(&dir);

        let result = match cmd.output() {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                let text = format!("{}\n{}", stdout, stderr);
                let diagnostics = match build_system {
                    crate::project::detector::BuildSystem::Maven => {
                        crate::project::maven::parse_errors(&text)
                    }
                    crate::project::detector::BuildSystem::Gradle => {
                        crate::project::gradle::parse_errors(&text)
                    }
                    crate::project::detector::BuildSystem::Cargo => {
                        crate::project::cargo_build::parse_errors(&text)
                    }
                    crate::project::detector::BuildSystem::Npm => {
                        crate::project::npm::parse_errors(&text)
                    }
                    crate::project::detector::BuildSystem::Make => {
                        crate::project::make::parse_errors(&text)
                    }
                    crate::project::detector::BuildSystem::None => Vec::new(),
                };

                crate::event::JobResult {
                    kind: crate::event::JobKind::Build,
                    output: text,
                    diagnostics,
                    success: output.status.success(),
                }
            }
            Err(err) => crate::event::JobResult {
                kind: crate::event::JobKind::Build,
                output: format!("Command failed: {err}"),
                diagnostics: Vec::new(),
                success: false,
            },
        };

        let _ = sender.send(crate::event::AppEvent::JobFinished(result));
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RightPanelRow {
    Header,
    Empty,
    Category,
    Goal(usize),
}

fn move_goal_selection(app: &mut App, delta: isize) {
    let goal_count = app.ui.goals.goals.len();
    if goal_count == 0 {
        app.ui.goals.selected = 0;
        app.ui.goals.scroll = 0;
        return;
    }

    let current = app.ui.goals.selected as isize;
    let max_index = goal_count.saturating_sub(1) as isize;
    let next = (current + delta).clamp(0, max_index) as usize;
    set_goal_selection(app, next);
}

fn set_goal_selection(app: &mut App, selected: usize) {
    let goal_count = app.ui.goals.goals.len();
    if goal_count == 0 {
        app.ui.goals.selected = 0;
        app.ui.goals.scroll = 0;
        return;
    }

    app.ui.goals.selected = selected.min(goal_count.saturating_sub(1));
    ensure_goal_visible(app);
}

fn ensure_goal_visible(app: &mut App) {
    let goal_count = app.ui.goals.goals.len();
    if goal_count == 0 {
        app.ui.goals.scroll = 0;
        return;
    }

    let selected = app.ui.goals.selected.min(goal_count.saturating_sub(1));
    let max_scroll = goal_count.saturating_sub(1);
    let visible_height = right_panel_height(app) as usize;
    if visible_height == 0 {
        app.ui.goals.scroll = selected as u16;
        return;
    }

    let mut scroll = (app.ui.goals.scroll as usize).min(max_scroll);
    if selected < scroll {
        scroll = selected;
    }

    while scroll < max_scroll
        && !right_panel_rows_for_scroll(app, scroll, visible_height)
            .iter()
            .any(|row| matches!(row, RightPanelRow::Goal(index) if *index == selected))
    {
        scroll += 1;
    }

    app.ui.goals.scroll = scroll as u16;
}

fn right_panel_rows_for_scroll(
    app: &App,
    scroll: usize,
    visible_height: usize,
) -> Vec<RightPanelRow> {
    if visible_height == 0 {
        return Vec::new();
    }

    let mut rows = Vec::new();
    rows.push(RightPanelRow::Header);

    if app.ui.goals.goals.is_empty() {
        if rows.len() < visible_height {
            rows.push(RightPanelRow::Empty);
        }
        return rows;
    }

    let mut current_category = String::new();
    for (index, goal) in app.ui.goals.goals.iter().enumerate().skip(scroll) {
        if rows.len() >= visible_height {
            break;
        }
        if goal.category != current_category {
            current_category = goal.category.clone();
            rows.push(RightPanelRow::Category);
            if rows.len() >= visible_height {
                break;
            }
        }
        rows.push(RightPanelRow::Goal(index));
    }

    rows
}

fn right_panel_goal_page_size(app: &App) -> usize {
    right_panel_height(app).saturating_sub(2).max(1) as usize
}

fn right_panel_left_edge(app: &App) -> u16 {
    app.ui.screen_width.saturating_sub(app.right_panel_width())
}

fn right_panel_top_row() -> u16 {
    1
}

fn right_panel_bottom_row(app: &App) -> u16 {
    panel_top_row(app).saturating_sub(1)
}

fn right_panel_height(app: &App) -> u16 {
    right_panel_bottom_row(app)
        .saturating_sub(right_panel_top_row())
        .saturating_add(1)
}

fn goal_at_right_panel_row(app: &App, row: u16) -> Option<usize> {
    if row < right_panel_top_row() || row > right_panel_bottom_row(app) {
        return None;
    }

    let local_row = row.saturating_sub(right_panel_top_row()) as usize;
    right_panel_rows_for_scroll(
        app,
        app.ui.goals.scroll as usize,
        right_panel_height(app) as usize,
    )
    .get(local_row)
    .and_then(|row| match row {
        RightPanelRow::Goal(index) => Some(*index),
        _ => None,
    })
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

fn handle_popup(app: &mut App, mods: KeyModifiers, code: KeyCode, events: &EventSender) {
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
        Some(crate::ui::popup::Popup::Replace {
            search,
            replace,
            active_field,
        }) => match code {
            KeyCode::Esc => {}
            KeyCode::Tab => {
                let next_field = if active_field == 0 { 1 } else { 0 };
                app.ui.popup = Some(crate::ui::popup::Popup::Replace {
                    search,
                    replace,
                    active_field: next_field,
                });
                return;
            }
            KeyCode::Enter => {
                // Find next
                if !search.is_empty() {
                    app.set_search_query(search.clone());
                }
                app.ui.popup = Some(crate::ui::popup::Popup::Replace {
                    search,
                    replace,
                    active_field,
                });
                return;
            }
            KeyCode::Backspace => {
                let mut s = search;
                let mut r = replace;
                if active_field == 0 {
                    s.pop();
                } else {
                    r.pop();
                }
                app.ui.popup = Some(crate::ui::popup::Popup::Replace {
                    search: s,
                    replace: r,
                    active_field,
                });
                return;
            }
            KeyCode::Char('h') if mods.contains(KeyModifiers::CONTROL) => {
                // Replace current match
                if !search.is_empty() {
                    app.set_search_query(search.clone());
                    app.replace_current_match(&replace);
                }
                app.ui.popup = Some(crate::ui::popup::Popup::Replace {
                    search,
                    replace,
                    active_field,
                });
                return;
            }
            KeyCode::Char('a') if mods.contains(KeyModifiers::CONTROL) => {
                // Replace all
                if !search.is_empty() {
                    let count = app.replace_all(&search, &replace);
                    if count > 0 {
                        app.set_search_query(search.clone());
                    }
                }
                app.ui.popup = Some(crate::ui::popup::Popup::Replace {
                    search,
                    replace,
                    active_field,
                });
                return;
            }
            KeyCode::Char(ch) => {
                let mut s = search;
                let mut r = replace;
                if active_field == 0 {
                    s.push(ch);
                } else {
                    r.push(ch);
                }
                app.ui.popup = Some(crate::ui::popup::Popup::Replace {
                    search: s,
                    replace: r,
                    active_field,
                });
                return;
            }
            _ => {
                app.ui.popup = Some(crate::ui::popup::Popup::Replace {
                    search,
                    replace,
                    active_field,
                });
                return;
            }
        },
        Some(crate::ui::popup::Popup::KeymapReference { scroll }) => match code {
            KeyCode::Char('j') | KeyCode::Down => {
                let next = scroll
                    .saturating_add(1)
                    .min(crate::ui::popup::keymap_max_scroll());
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
            if begin_resize_drag(app, col, row) {
                return;
            }
            handle_mouse_click(app, col, row, events);
        }
        MouseEventKind::Drag(crossterm::event::MouseButton::Left) => {
            if app.ui.active_resize.is_none() && begin_resize_drag(app, col, row) {
                return;
            }
            let _ = apply_resize_drag(app, col, row);
        }
        MouseEventKind::Up(crossterm::event::MouseButton::Left) => {
            app.ui.active_resize = None;
        }
        MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
            handle_scroll(app, col, row, mouse.kind);
        }
        _ => {}
    }
}

fn begin_resize_drag(app: &mut App, col: u16, row: u16) -> bool {
    if app.ui.sidebar_visible && is_sidebar_resize_handle(app, col, row) {
        app.ui.active_resize = Some(ResizeTarget::Sidebar);
        app.ui.focused_panel = FocusedPanel::Sidebar;
        app.set_sidebar_width(col.max(1));
        return true;
    }

    if app.ui.right_panel_visible && is_right_panel_resize_handle(app, col, row) {
        app.ui.active_resize = Some(ResizeTarget::RightPanel);
        app.ui.focused_panel = FocusedPanel::RightPanel;
        app.set_right_panel_width(app.ui.screen_width.saturating_sub(col));
        return true;
    }

    if app.ui.panel_visible && is_bottom_panel_resize_handle(app, row) {
        app.ui.active_resize = Some(ResizeTarget::BottomPanel);
        app.ui.focused_panel = FocusedPanel::BottomPanel;
        app.set_panel_height(app.ui.screen_height.saturating_sub(1).saturating_sub(row));
        return true;
    }

    false
}

fn apply_resize_drag(app: &mut App, col: u16, row: u16) -> bool {
    match app.ui.active_resize {
        Some(ResizeTarget::Sidebar) => {
            app.set_sidebar_width(col.max(1));
            true
        }
        Some(ResizeTarget::RightPanel) => {
            app.set_right_panel_width(app.ui.screen_width.saturating_sub(col));
            true
        }
        Some(ResizeTarget::BottomPanel) => {
            app.set_panel_height(app.ui.screen_height.saturating_sub(1).saturating_sub(row));
            true
        }
        None => false,
    }
}

fn is_sidebar_resize_handle(app: &App, col: u16, row: u16) -> bool {
    row >= 1 && row < panel_top_row(app) && col + 1 == app.sidebar_width()
}

fn is_right_panel_resize_handle(app: &App, col: u16, row: u16) -> bool {
    let left = right_panel_left_edge(app);
    row >= 1 && row < panel_top_row(app) && col == left
}

fn is_bottom_panel_resize_handle(app: &App, row: u16) -> bool {
    row == panel_top_row(app)
}

fn handle_scroll(app: &mut App, col: u16, row: u16, kind: MouseEventKind) {
    let scroll_lines: usize = 3;

    if app.ui.panel_visible
        && app.ui.panel_tab != PanelTab::Terminal
        && row > panel_header_row(app)
        && row < app.ui.screen_height.saturating_sub(1)
    {
        match kind {
            MouseEventKind::ScrollUp => app.scroll_active_panel_by(-(scroll_lines as isize)),
            MouseEventKind::ScrollDown => app.scroll_active_panel_by(scroll_lines as isize),
            _ => {}
        }
        app.ui.focused_panel = FocusedPanel::BottomPanel;
        return;
    }

    if app.ui.sidebar_visible && col < app.sidebar_width() {
        let max = app.workspace.file_tree.entries.len().saturating_sub(1);
        match kind {
            MouseEventKind::ScrollUp => {
                app.workspace.tree_selection =
                    app.workspace.tree_selection.saturating_sub(scroll_lines);
            }
            MouseEventKind::ScrollDown => {
                app.workspace.tree_selection =
                    (app.workspace.tree_selection + scroll_lines).min(max);
            }
            _ => {}
        }
        ensure_tree_visible(app);
        return;
    }

    if app.ui.right_panel_visible
        && col >= right_panel_left_edge(app)
        && row >= right_panel_top_row()
        && row <= right_panel_bottom_row(app)
    {
        match kind {
            MouseEventKind::ScrollUp => move_goal_selection(app, -(scroll_lines as isize)),
            MouseEventKind::ScrollDown => move_goal_selection(app, scroll_lines as isize),
            _ => {}
        }
        app.ui.focused_panel = FocusedPanel::RightPanel;
        return;
    }

    match kind {
        MouseEventKind::ScrollUp => {
            app.editor.cursor.line = app.editor.cursor.line.saturating_sub(scroll_lines);
        }
        MouseEventKind::ScrollDown => {
            let total = app.current_buffer().map(|b| b.line_count()).unwrap_or(0);
            app.editor.cursor.line =
                (app.editor.cursor.line + scroll_lines).min(total.saturating_sub(1));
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

    let editor_x = editor_x_offset(app);
    if row == 1 && col >= editor_x && col < editor_right_edge(app) {
        let local_col = col - editor_x;
        if let Some(tab_index) = hit_test_tab_close(app, local_col) {
            app.close_tab_at(tab_index);
            return;
        }
        if let Some(tab_index) = hit_test_tab(app, local_col) {
            if tab_index < app.editor.buffers.len() {
                app.editor.active_buffer = tab_index;
                app.editor.cursor = crate::editor::cursor::Cursor::default();
                app.editor.scroll_offset = 0;
                app.refresh_search_matches();
                app.ui.focused_panel = FocusedPanel::Editor;
            }
        }
        return;
    }

    if app.ui.panel_visible
        && row >= panel_top_row(app)
        && row < app.ui.screen_height.saturating_sub(1)
    {
        handle_bottom_panel_click(app, col, row, events);
        return;
    }

    if app.ui.sidebar_visible && col < app.sidebar_width() {
        handle_sidebar_click(app, row);
        return;
    }

    if app.ui.right_panel_visible
        && col >= right_panel_left_edge(app)
        && row >= right_panel_top_row()
        && row <= right_panel_bottom_row(app)
    {
        handle_right_panel_click(app, row, events);
        return;
    }

    if row >= editor_top_row()
        && row < editor_bottom_row(app)
        && col >= editor_x
        && col < editor_right_edge(app)
    {
        handle_editor_click(app, col, row);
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

fn handle_bottom_panel_click(app: &mut App, col: u16, row: u16, events: &EventSender) {
    app.ui.focused_panel = FocusedPanel::BottomPanel;
    if row == panel_header_row(app) {
        let local_col = col;
        if let Some(tab) = hit_test_panel_tab(local_col) {
            app.ui.panel_tab = tab;
            if tab == PanelTab::Terminal {
                let _ = app.ensure_terminal(events);
            }
        }
    }
}

fn handle_right_panel_click(app: &mut App, row: u16, events: &EventSender) {
    app.ui.focused_panel = FocusedPanel::RightPanel;

    if let Some(goal_index) = goal_at_right_panel_row(app, row) {
        set_goal_selection(app, goal_index);
        if let Some(goal) = app.ui.goals.goals.get(goal_index) {
            let command = goal.command.clone();
            run_goal_command(app, &command, events);
        }
    }
}

fn handle_editor_click(app: &mut App, col: u16, row: u16) {
    app.ui.focused_panel = FocusedPanel::Editor;

    let Some((line_count, line_len)) = app.current_buffer().map(|buf| {
        let line_num_width = format!("{}", buf.line_count().max(1)).len().max(3) as u16;
        let gutter_width = 2 + line_num_width + 1;
        let text_x = editor_x_offset(app) + gutter_width;
        let line =
            app.editor.scroll_offset as usize + row.saturating_sub(editor_top_row()) as usize;
        let max_line = buf.line_count().saturating_sub(1);
        let line = line.min(max_line);
        let line_len = buf.line_len(line);
        let col = if col <= text_x {
            0
        } else {
            (col - text_x) as usize
        }
        .min(line_len);
        (line, col)
    }) else {
        return;
    };
    app.editor.cursor.line = line_count;
    app.editor.cursor.col = line_len;
    app.editor.cursor.preferred_col = app.editor.cursor.col;
    ensure_cursor_visible(app);
}

fn editor_x_offset(app: &App) -> u16 {
    if app.ui.sidebar_visible {
        app.sidebar_width()
    } else {
        0
    }
}

fn editor_right_edge(app: &App) -> u16 {
    app.ui
        .screen_width
        .saturating_sub(if app.ui.right_panel_visible {
            app.right_panel_width()
        } else {
            0
        })
}

fn editor_top_row() -> u16 {
    2
}

fn editor_bottom_row(app: &App) -> u16 {
    app.ui
        .screen_height
        .saturating_sub(1)
        .saturating_sub(app.panel_height())
}

fn panel_top_row(app: &App) -> u16 {
    app.ui
        .screen_height
        .saturating_sub(1)
        .saturating_sub(app.panel_height())
}

fn panel_header_row(app: &App) -> u16 {
    panel_top_row(app).saturating_add(1)
}

fn hit_test_panel_tab(local_col: u16) -> Option<PanelTab> {
    let tabs = [
        (PanelTab::Build, " Build "),
        (PanelTab::Terminal, " Terminal "),
        (PanelTab::Problems, " Problems "),
        (PanelTab::Debug, " Debug "),
    ];

    let mut x = 0u16;
    for (index, (tab, label)) in tabs.iter().enumerate() {
        let width = label.len() as u16;
        if local_col >= x && local_col < x + width {
            return Some(*tab);
        }
        x += width;
        if index + 1 < tabs.len() {
            x += 1;
        }
    }
    None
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

    // ── handle_event tests ─────────────────────────────────

    fn make_text_app(text: &str) -> App {
        let mut app = App::new();
        let mut buf = Buffer::new();
        buf.content = ropey::Rope::from_str(text);
        buf.path = Some(PathBuf::from("test.txt"));
        app.editor.buffers.push(buf);
        app
    }

    fn key_event(code: KeyCode, mods: KeyModifiers) -> AppEvent {
        use crossterm::event::{KeyEvent, KeyEventKind, KeyEventState};
        AppEvent::Key(KeyEvent {
            code,
            modifiers: mods,
            kind: KeyEventKind::Press,
            state: KeyEventState::empty(),
        })
    }

    fn mouse_event(col: u16, row: u16) -> AppEvent {
        AppEvent::Mouse(MouseEvent {
            kind: MouseEventKind::Down(crossterm::event::MouseButton::Left),
            column: col,
            row,
            modifiers: KeyModifiers::NONE,
        })
    }

    fn scroll_event(col: u16, row: u16, kind: MouseEventKind) -> AppEvent {
        AppEvent::Mouse(MouseEvent {
            kind,
            column: col,
            row,
            modifiers: KeyModifiers::NONE,
        })
    }

    fn drag_event(col: u16, row: u16) -> AppEvent {
        AppEvent::Mouse(MouseEvent {
            kind: MouseEventKind::Drag(crossterm::event::MouseButton::Left),
            column: col,
            row,
            modifiers: KeyModifiers::NONE,
        })
    }

    fn mouse_up_event(col: u16, row: u16) -> AppEvent {
        AppEvent::Mouse(MouseEvent {
            kind: MouseEventKind::Up(crossterm::event::MouseButton::Left),
            column: col,
            row,
            modifiers: KeyModifiers::NONE,
        })
    }

    fn sender() -> EventSender {
        EventSender::test_sender()
    }

    fn prime_terminal(
        app: &mut App,
    ) -> std::sync::mpsc::Receiver<crate::terminal::TerminalCommand> {
        let (tx, rx) = std::sync::mpsc::channel();
        app.terminal.writer_tx = Some(tx);
        app.terminal.status = crate::terminal::TerminalStatus::Running;
        rx
    }

    fn make_goal(label: &str, command: &str, category: &str) -> crate::app::GoalEntry {
        crate::app::GoalEntry {
            label: label.into(),
            command: command.into(),
            category: category.into(),
        }
    }

    fn attach_test_project(app: &mut App) {
        app.workspace.project = Some(crate::project::detector::ProjectInfo {
            name: "test".into(),
            root_dir: std::env::temp_dir(),
            build_system: crate::project::detector::BuildSystem::None,
            is_spring_boot: false,
        });
    }

    fn row_for_goal(app: &App, goal_index: usize) -> u16 {
        let rows = right_panel_rows_for_scroll(
            app,
            app.ui.goals.scroll as usize,
            right_panel_height(app) as usize,
        );
        let local_row = rows
            .iter()
            .position(|row| matches!(row, RightPanelRow::Goal(index) if *index == goal_index))
            .expect("goal row should be visible");
        right_panel_top_row() + local_row as u16
    }

    #[test]
    fn test_handle_resize_event() {
        let mut app = make_text_app("hi");
        let events = sender();
        handle_event(&mut app, &AppEvent::Resize(80, 24), &events);
        assert_eq!(app.ui.screen_width, 80);
        assert_eq!(app.ui.screen_height, 24);
    }

    #[test]
    fn test_handle_ctrl_q_quits() {
        let mut app = make_text_app("hi");
        let events = sender();
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('q'), KeyModifiers::CONTROL),
            &events,
        );
        assert!(!app.ui.running);
    }

    #[test]
    fn test_handle_ctrl_z_undoes() {
        let mut app = make_text_app("ab");
        let events = sender();
        if let Some(buf) = app.current_buffer_mut() {
            buf.insert_char(0, 2, 'c');
        }
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "abc");
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('z'), KeyModifiers::CONTROL),
            &events,
        );
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "ab");
    }

    #[test]
    fn test_handle_ctrl_c_copies() {
        let mut app = make_text_app("hello\n");
        let events = sender();
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('c'), KeyModifiers::CONTROL),
            &events,
        );
        assert_eq!(app.editor.clipboard, "hello\n");
    }

    #[test]
    fn test_handle_ctrl_f_opens_search() {
        let mut app = make_text_app("hello");
        let events = sender();
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('f'), KeyModifiers::CONTROL),
            &events,
        );
        assert!(matches!(
            app.ui.popup,
            Some(crate::ui::popup::Popup::Search { .. })
        ));
    }

    #[test]
    fn test_handle_ctrl_h_opens_replace() {
        let mut app = make_text_app("hello");
        let events = sender();
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('h'), KeyModifiers::CONTROL),
            &events,
        );
        assert!(matches!(
            app.ui.popup,
            Some(crate::ui::popup::Popup::Replace { .. })
        ));
    }

    #[test]
    fn test_handle_ctrl_g_opens_goto() {
        let mut app = make_text_app("hello");
        let events = sender();
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('g'), KeyModifiers::CONTROL),
            &events,
        );
        assert!(matches!(
            app.ui.popup,
            Some(crate::ui::popup::Popup::GotoLine { .. })
        ));
    }

    #[test]
    fn test_handle_ctrl_shift_n_opens_files_palette() {
        let mut app = make_text_app("hello");
        let events = sender();
        handle_event(
            &mut app,
            &key_event(
                KeyCode::Char('N'),
                KeyModifiers::CONTROL | KeyModifiers::SHIFT,
            ),
            &events,
        );
        assert!(matches!(
            app.ui.command_palette.as_ref().map(|cp| &cp.mode),
            Some(crate::ui::command_pal::PaletteMode::File)
        ));
    }

    #[test]
    fn test_handle_ctrl_shift_o_opens_class_palette_with_lowercase_char() {
        let mut app = make_text_app("hello");
        let events = sender();
        handle_event(
            &mut app,
            &key_event(
                KeyCode::Char('o'),
                KeyModifiers::CONTROL | KeyModifiers::SHIFT,
            ),
            &events,
        );
        assert!(matches!(
            app.ui.command_palette.as_ref().map(|cp| &cp.mode),
            Some(crate::ui::command_pal::PaletteMode::Class)
        ));
    }

    #[test]
    fn test_handle_ctrl_shift_m_opens_member_palette() {
        let mut app = make_text_app("hello");
        let events = sender();
        handle_event(
            &mut app,
            &key_event(
                KeyCode::Char('M'),
                KeyModifiers::CONTROL | KeyModifiers::SHIFT,
            ),
            &events,
        );
        assert!(matches!(
            app.ui.command_palette.as_ref().map(|cp| &cp.mode),
            Some(crate::ui::command_pal::PaletteMode::Member)
        ));
    }

    #[test]
    fn test_handle_ctrl_shift_s_saves_current_file() {
        let dir = std::env::temp_dir().join("jjed_test_ctrl_shift_s");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("file.txt");
        std::fs::write(&path, "old").unwrap();

        let mut app = App::new();
        let mut buf = Buffer::new();
        buf.path = Some(path.clone());
        buf.content = ropey::Rope::from_str("new");
        buf.modified = true;
        app.editor.buffers.push(buf);
        let events = sender();

        handle_event(
            &mut app,
            &key_event(
                KeyCode::Char('S'),
                KeyModifiers::CONTROL | KeyModifiers::SHIFT,
            ),
            &events,
        );

        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_terminal_focus_ctrl_shift_n_opens_files_palette() {
        let mut app = make_text_app("hello");
        app.ui.panel_visible = true;
        app.ui.panel_tab = PanelTab::Terminal;
        app.ui.focused_panel = FocusedPanel::BottomPanel;
        let _rx = prime_terminal(&mut app);
        let events = sender();

        handle_event(
            &mut app,
            &key_event(
                KeyCode::Char('N'),
                KeyModifiers::CONTROL | KeyModifiers::SHIFT,
            ),
            &events,
        );

        assert!(matches!(
            app.ui.command_palette.as_ref().map(|cp| &cp.mode),
            Some(crate::ui::command_pal::PaletteMode::File)
        ));
    }

    #[test]
    fn test_terminal_focus_ctrl_shift_p_opens_command_palette() {
        let mut app = make_text_app("hello");
        app.ui.panel_visible = true;
        app.ui.panel_tab = PanelTab::Terminal;
        app.ui.focused_panel = FocusedPanel::BottomPanel;
        let _rx = prime_terminal(&mut app);
        let events = sender();

        handle_event(
            &mut app,
            &key_event(
                KeyCode::Char('P'),
                KeyModifiers::CONTROL | KeyModifiers::SHIFT,
            ),
            &events,
        );

        assert!(matches!(
            app.ui.command_palette.as_ref().map(|cp| &cp.mode),
            Some(crate::ui::command_pal::PaletteMode::Command)
        ));
    }

    #[test]
    fn test_terminal_focus_ctrl_f_opens_search() {
        let mut app = make_text_app("hello");
        app.ui.panel_visible = true;
        app.ui.panel_tab = PanelTab::Terminal;
        app.ui.focused_panel = FocusedPanel::BottomPanel;
        let _rx = prime_terminal(&mut app);
        let events = sender();

        handle_event(
            &mut app,
            &key_event(KeyCode::Char('f'), KeyModifiers::CONTROL),
            &events,
        );

        assert!(matches!(
            app.ui.popup,
            Some(crate::ui::popup::Popup::Search { .. })
        ));
    }

    #[test]
    fn test_terminal_focus_alt_1_toggles_sidebar() {
        let mut app = make_text_app("hello");
        app.ui.panel_visible = true;
        app.ui.panel_tab = PanelTab::Terminal;
        app.ui.focused_panel = FocusedPanel::BottomPanel;
        let _rx = prime_terminal(&mut app);
        let events = sender();
        let was = app.ui.sidebar_visible;

        handle_event(
            &mut app,
            &key_event(KeyCode::Char('1'), KeyModifiers::ALT),
            &events,
        );

        assert_ne!(app.ui.sidebar_visible, was);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn test_handle_super_p_opens_command_palette() {
        let mut app = make_text_app("hello");
        let events = sender();

        handle_event(
            &mut app,
            &key_event(KeyCode::Char('p'), KeyModifiers::SUPER),
            &events,
        );

        assert!(matches!(
            app.ui.command_palette.as_ref().map(|cp| &cp.mode),
            Some(crate::ui::command_pal::PaletteMode::Command)
        ));
    }

    #[test]
    fn test_handle_ctrl_b_shows_not_implemented_message() {
        let mut app = make_text_app("hello");
        let events = sender();
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('b'), KeyModifiers::CONTROL),
            &events,
        );
        assert!(matches!(
            app.ui.popup,
            Some(crate::ui::popup::Popup::Message { .. })
        ));
    }

    #[test]
    fn test_handle_alt_f7_shows_find_usages_message() {
        let mut app = make_text_app("hello");
        let events = sender();
        handle_event(
            &mut app,
            &key_event(KeyCode::F(7), KeyModifiers::ALT),
            &events,
        );
        assert!(matches!(
            app.ui.popup,
            Some(crate::ui::popup::Popup::Message { .. })
        ));
    }

    #[test]
    fn test_handle_ctrl_f9_builds_project() {
        let mut app = make_text_app("hello");
        app.workspace.project = Some(crate::project::detector::ProjectInfo {
            name: "test".into(),
            root_dir: std::env::temp_dir(),
            build_system: crate::project::detector::BuildSystem::Cargo,
            is_spring_boot: false,
        });
        let events = sender();
        handle_event(
            &mut app,
            &key_event(KeyCode::F(9), KeyModifiers::CONTROL),
            &events,
        );
        assert_eq!(app.jobs.active, Some(crate::event::JobKind::Build));
    }

    #[test]
    fn test_handle_alt_1_toggles_sidebar() {
        let mut app = make_text_app("hello");
        let events = sender();
        let was = app.ui.sidebar_visible;
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('1'), KeyModifiers::ALT),
            &events,
        );
        assert_ne!(app.ui.sidebar_visible, was);
    }

    #[test]
    fn test_handle_alt_3_toggles_right_panel() {
        let mut app = make_text_app("hello");
        let events = sender();
        let was = app.ui.right_panel_visible;
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('3'), KeyModifiers::ALT),
            &events,
        );
        assert_ne!(app.ui.right_panel_visible, was);
    }

    #[test]
    fn test_handle_alt_2_focuses_editor() {
        let mut app = make_text_app("hello");
        let events = sender();
        app.ui.focused_panel = FocusedPanel::RightPanel;
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('2'), KeyModifiers::ALT),
            &events,
        );
        assert_eq!(app.ui.focused_panel, FocusedPanel::Editor);
    }

    #[test]
    fn test_handle_alt_4_toggles_bottom_panel() {
        let mut app = make_text_app("hello");
        let events = sender();
        let was = app.ui.panel_visible;
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('4'), KeyModifiers::ALT),
            &events,
        );
        assert_ne!(app.ui.panel_visible, was);
        assert_eq!(app.ui.focused_panel, FocusedPanel::BottomPanel);
    }

    #[test]
    fn test_handle_ctrl_tab_next_tab() {
        let mut app = make_app(&[("A.java", false), ("B.java", false)]);
        let events = sender();
        assert_eq!(app.editor.active_buffer, 0);
        handle_event(
            &mut app,
            &key_event(KeyCode::Tab, KeyModifiers::CONTROL),
            &events,
        );
        assert_eq!(app.editor.active_buffer, 1);
    }

    #[test]
    fn test_normal_mode_i_enters_insert() {
        let mut app = make_text_app("hi");
        let events = sender();
        app.editor.mode = EditorMode::Normal;
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('i'), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.editor.mode, EditorMode::Insert);
    }

    #[test]
    fn test_insert_mode_esc_returns_normal() {
        let mut app = make_text_app("hi");
        let events = sender();
        app.editor.mode = EditorMode::Insert;
        handle_event(
            &mut app,
            &key_event(KeyCode::Esc, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.editor.mode, EditorMode::Normal);
    }

    #[test]
    fn test_insert_mode_char() {
        let mut app = make_text_app("ab");
        let events = sender();
        app.editor.mode = EditorMode::Insert;
        app.editor.cursor.line = 0;
        app.editor.cursor.col = 2;
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('c'), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "abc");
    }

    #[test]
    fn test_insert_mode_backspace() {
        let mut app = make_text_app("abc");
        let events = sender();
        app.editor.mode = EditorMode::Insert;
        app.editor.cursor.line = 0;
        app.editor.cursor.col = 3;
        handle_event(
            &mut app,
            &key_event(KeyCode::Backspace, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "ab");
    }

    #[test]
    fn test_insert_mode_enter() {
        let mut app = make_text_app("ab");
        let events = sender();
        app.editor.mode = EditorMode::Insert;
        app.editor.cursor.line = 0;
        app.editor.cursor.col = 1;
        handle_event(
            &mut app,
            &key_event(KeyCode::Enter, KeyModifiers::NONE),
            &events,
        );
        assert!(app
            .current_buffer()
            .unwrap()
            .content
            .to_string()
            .contains('\n'));
    }

    #[test]
    fn test_normal_mode_hjkl() {
        let mut app = make_text_app("hello\nworld\n");
        let events = sender();
        app.editor.mode = EditorMode::Normal;
        app.editor.cursor.line = 0;
        app.editor.cursor.col = 0;

        // l = right
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('l'), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.editor.cursor.col, 1);

        // h = left
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('h'), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.editor.cursor.col, 0);

        // j = down
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('j'), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.editor.cursor.line, 1);

        // k = up
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('k'), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.editor.cursor.line, 0);
    }

    #[test]
    fn test_normal_mode_g_goes_to_top() {
        let mut app = make_text_app("a\nb\nc\n");
        let events = sender();
        app.editor.cursor.line = 2;
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('g'), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.editor.cursor.line, 0);
    }

    #[test]
    fn test_normal_mode_x_deletes() {
        let mut app = make_text_app("abc");
        let events = sender();
        app.editor.cursor.col = 1;
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('x'), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "ac");
    }

    #[test]
    fn test_normal_mode_d_deletes_line() {
        let mut app = make_text_app("hello\nworld\n");
        let events = sender();
        app.editor.cursor.line = 0;
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('d'), KeyModifiers::NONE),
            &events,
        );
        assert!(app
            .current_buffer()
            .unwrap()
            .content
            .to_string()
            .starts_with("world"));
    }

    #[test]
    fn test_normal_mode_n_search_forward() {
        let mut app = make_text_app("aaa\naaa\naaa");
        let events = sender();
        app.set_search_query("aaa".to_string());
        let initial_match = app.editor.selected_search_match;
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('n'), KeyModifiers::NONE),
            &events,
        );
        assert_ne!(app.editor.selected_search_match, initial_match);
    }

    #[test]
    fn test_handle_f6_cycles_focus() {
        let mut app = make_text_app("hi");
        let events = sender();
        app.ui.sidebar_visible = true;
        app.ui.focused_panel = FocusedPanel::Editor;
        handle_event(
            &mut app,
            &key_event(KeyCode::F(6), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.focused_panel, FocusedPanel::Sidebar);
    }

    #[test]
    fn test_handle_job_finished() {
        let mut app = make_text_app("hi");
        let result = JobResult {
            kind: crate::event::JobKind::Build,
            output: "Build OK".to_string(),
            diagnostics: Vec::new(),
            success: true,
        };
        handle_job_finished(&mut app, &result);
        assert!(app.jobs.build_output.contains("Build OK"));
        assert!(app.jobs.active.is_none());
    }

    #[test]
    fn test_handle_job_finished_failure() {
        let mut app = make_text_app("hi");
        let result = JobResult {
            kind: crate::event::JobKind::Build,
            output: "Error".to_string(),
            diagnostics: Vec::new(),
            success: false,
        };
        handle_job_finished(&mut app, &result);
        assert!(app.ui.panel_visible);
        assert_eq!(app.ui.panel_tab, PanelTab::Build);
    }

    #[test]
    fn test_handle_debug_stopped_event() {
        let mut app = make_text_app("hi");
        let msg = crate::debug::protocol::DapMessage {
            seq: 1,
            msg_type: "event".to_string(),
            command: None,
            arguments: None,
            body: Some(serde_json::json!({"reason": "breakpoint", "threadId": 1})),
            success: None,
            request_seq: None,
            event: Some("stopped".to_string()),
        };
        handle_debug_message(&mut app, &msg);
        assert_eq!(app.debug.status, crate::debug::state::DebugStatus::Stopped);
    }

    #[test]
    fn test_handle_debug_stopped_event_requests_stack_trace() {
        let mut app = make_text_app("hi");
        let (tx, rx) = std::sync::mpsc::channel();
        app.debug.worker_tx = Some(tx);
        let msg = crate::debug::protocol::DapMessage {
            seq: 2,
            msg_type: "event".to_string(),
            command: None,
            arguments: None,
            body: Some(serde_json::json!({"reason": "breakpoint", "threadId": 7})),
            success: None,
            request_seq: None,
            event: Some("stopped".to_string()),
        };
        handle_debug_message(&mut app, &msg);
        assert!(matches!(
            rx.recv().unwrap(),
            crate::debug::state::DebugWorkerCommand::StackTrace(7)
        ));
    }

    #[test]
    fn test_handle_debug_terminated_event() {
        let mut app = make_text_app("hi");
        app.debug.active = true;
        let msg = crate::debug::protocol::DapMessage {
            seq: 2,
            msg_type: "event".to_string(),
            command: None,
            arguments: None,
            body: None,
            success: None,
            request_seq: None,
            event: Some("terminated".to_string()),
        };
        handle_debug_message(&mut app, &msg);
        assert_eq!(
            app.debug.status,
            crate::debug::state::DebugStatus::Terminated
        );
        assert!(!app.debug.active);
    }

    #[test]
    fn test_handle_debug_output_event() {
        let mut app = make_text_app("hi");
        let msg = crate::debug::protocol::DapMessage {
            seq: 3,
            msg_type: "event".to_string(),
            command: None,
            arguments: None,
            body: Some(serde_json::json!({"output": "hello world\n"})),
            success: None,
            request_seq: None,
            event: Some("output".to_string()),
        };
        handle_debug_message(&mut app, &msg);
        assert!(app.debug.output.contains("hello world"));
    }

    #[test]
    fn test_handle_debug_stack_trace_response() {
        let mut app = make_text_app("hi");
        let msg = crate::debug::protocol::DapMessage {
            seq: 4,
            msg_type: "response".to_string(),
            command: Some("stackTrace".to_string()),
            arguments: None,
            body: Some(serde_json::json!({
                "stackFrames": [
                    {"id": 1, "name": "main", "source": {"path": "/src/Main.java"}, "line": 10}
                ]
            })),
            success: Some(true),
            request_seq: Some(3),
            event: None,
        };
        handle_debug_message(&mut app, &msg);
        assert_eq!(app.debug.stack_frames.len(), 1);
        assert_eq!(app.debug.current_line, Some(9)); // 0-based
    }

    #[test]
    fn test_handle_debug_stack_trace_response_requests_scopes() {
        let mut app = make_text_app("hi");
        let (tx, rx) = std::sync::mpsc::channel();
        app.debug.worker_tx = Some(tx);
        let msg = crate::debug::protocol::DapMessage {
            seq: 5,
            msg_type: "response".to_string(),
            command: Some("stackTrace".to_string()),
            arguments: None,
            body: Some(serde_json::json!({
                "stackFrames": [
                    {"id": 11, "name": "main", "source": {"path": "/src/Main.java"}, "line": 10}
                ]
            })),
            success: Some(true),
            request_seq: Some(3),
            event: None,
        };
        handle_debug_message(&mut app, &msg);
        assert!(matches!(
            rx.recv().unwrap(),
            crate::debug::state::DebugWorkerCommand::Scopes(11)
        ));
    }

    #[test]
    fn test_handle_debug_scopes_response_requests_variables() {
        let mut app = make_text_app("hi");
        let (tx, rx) = std::sync::mpsc::channel();
        app.debug.worker_tx = Some(tx);
        let msg = crate::debug::protocol::DapMessage {
            seq: 6,
            msg_type: "response".to_string(),
            command: Some("scopes".to_string()),
            arguments: None,
            body: Some(serde_json::json!({
                "scopes": [
                    {"name": "Locals", "variablesReference": 42}
                ]
            })),
            success: Some(true),
            request_seq: Some(5),
            event: None,
        };
        handle_debug_message(&mut app, &msg);
        assert!(matches!(
            rx.recv().unwrap(),
            crate::debug::state::DebugWorkerCommand::Variables(42)
        ));
    }

    #[test]
    fn test_handle_debug_variables_response() {
        let mut app = make_text_app("hi");
        let msg = crate::debug::protocol::DapMessage {
            seq: 5,
            msg_type: "response".to_string(),
            command: Some("variables".to_string()),
            arguments: None,
            body: Some(serde_json::json!({
                "variables": [
                    {"name": "x", "value": "42", "type": "int"}
                ]
            })),
            success: Some(true),
            request_seq: Some(4),
            event: None,
        };
        handle_debug_message(&mut app, &msg);
        assert_eq!(app.debug.variables.len(), 1);
        assert_eq!(app.debug.variables[0].name, "x");
    }

    #[test]
    fn test_sidebar_keys_enter_opens_file() {
        let dir = std::env::temp_dir().join("jjed_test_sidebar_keys");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("test.txt"), "hello").unwrap();

        let mut app = make_text_app("hi");
        app.workspace.file_tree = crate::project::tree::FileTree::from_dir(&dir);
        app.ui.focused_panel = FocusedPanel::Sidebar;
        app.workspace.tree_selection = 0;

        let events = sender();
        // Down key
        handle_event(
            &mut app,
            &key_event(KeyCode::Down, KeyModifiers::NONE),
            &events,
        );
        // Esc returns to editor
        handle_event(
            &mut app,
            &key_event(KeyCode::Esc, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.focused_panel, FocusedPanel::Editor);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_bottom_panel_tab_cycling() {
        let mut app = make_text_app("hi");
        app.ui.focused_panel = FocusedPanel::BottomPanel;
        app.ui.panel_tab = PanelTab::Build;
        let _rx = prime_terminal(&mut app);
        let events = sender();
        handle_event(
            &mut app,
            &key_event(KeyCode::Tab, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.panel_tab, PanelTab::Terminal);
        handle_event(
            &mut app,
            &key_event(KeyCode::Right, KeyModifiers::ALT),
            &events,
        );
        assert_eq!(app.ui.panel_tab, PanelTab::Problems);
        handle_event(
            &mut app,
            &key_event(KeyCode::Tab, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.panel_tab, PanelTab::Debug);
        handle_event(
            &mut app,
            &key_event(KeyCode::Tab, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.panel_tab, PanelTab::Build);
    }

    #[test]
    fn test_bottom_panel_left_cycles_backward() {
        let mut app = make_text_app("hi");
        app.ui.focused_panel = FocusedPanel::BottomPanel;
        app.ui.panel_tab = PanelTab::Build;
        let events = sender();
        handle_event(
            &mut app,
            &key_event(KeyCode::Left, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.panel_tab, PanelTab::Debug);
    }

    // ── More insert mode tests ─────────────────────────────

    #[test]
    fn test_insert_mode_tab() {
        let mut app = make_text_app("ab");
        let events = sender();
        app.editor.mode = EditorMode::Insert;
        app.editor.cursor.col = 1;
        handle_event(
            &mut app,
            &key_event(KeyCode::Tab, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "a    b");
        assert_eq!(app.editor.cursor.col, 5);
    }

    #[test]
    fn test_insert_mode_delete() {
        let mut app = make_text_app("abc");
        let events = sender();
        app.editor.mode = EditorMode::Insert;
        app.editor.cursor.col = 1;
        handle_event(
            &mut app,
            &key_event(KeyCode::Delete, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "ac");
    }

    #[test]
    fn test_insert_mode_left_right() {
        let mut app = make_text_app("abc");
        let events = sender();
        app.editor.mode = EditorMode::Insert;
        app.editor.cursor.col = 1;

        handle_event(
            &mut app,
            &key_event(KeyCode::Right, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.editor.cursor.col, 2);

        handle_event(
            &mut app,
            &key_event(KeyCode::Left, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.editor.cursor.col, 1);
    }

    #[test]
    fn test_insert_mode_up_down() {
        let mut app = make_text_app("abc\ndef\n");
        let events = sender();
        app.editor.mode = EditorMode::Insert;
        app.editor.cursor.line = 0;

        handle_event(
            &mut app,
            &key_event(KeyCode::Down, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.editor.cursor.line, 1);

        handle_event(
            &mut app,
            &key_event(KeyCode::Up, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.editor.cursor.line, 0);
    }

    #[test]
    fn test_insert_mode_home_end() {
        let mut app = make_text_app("hello");
        let events = sender();
        app.editor.mode = EditorMode::Insert;
        app.editor.cursor.col = 2;

        handle_event(
            &mut app,
            &key_event(KeyCode::Home, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.editor.cursor.col, 0);

        handle_event(
            &mut app,
            &key_event(KeyCode::End, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.editor.cursor.col, 5);
    }

    #[test]
    fn test_insert_mode_auto_close_bracket() {
        let mut app = make_text_app("");
        let events = sender();
        app.editor.mode = EditorMode::Insert;
        app.editor.cursor.col = 0;
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('('), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "()");
        assert_eq!(app.editor.cursor.col, 1);
    }

    #[test]
    fn test_insert_mode_auto_close_brace() {
        let mut app = make_text_app("");
        let events = sender();
        app.editor.mode = EditorMode::Insert;
        app.editor.cursor.col = 0;
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('{'), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "{}");
    }

    #[test]
    fn test_insert_mode_auto_close_quote() {
        let mut app = make_text_app("");
        let events = sender();
        app.editor.mode = EditorMode::Insert;
        app.editor.cursor.col = 0;
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('"'), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "\"\"");
    }

    #[test]
    fn test_insert_mode_backspace_join_lines() {
        let mut app = make_text_app("abc\ndef");
        let events = sender();
        app.editor.mode = EditorMode::Insert;
        app.editor.cursor.line = 1;
        app.editor.cursor.col = 0;
        handle_event(
            &mut app,
            &key_event(KeyCode::Backspace, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "abcdef");
        assert_eq!(app.editor.cursor.line, 0);
        assert_eq!(app.editor.cursor.col, 3);
    }

    #[test]
    fn test_insert_mode_enter_auto_indent() {
        let mut app = make_text_app("    hello");
        let events = sender();
        app.editor.mode = EditorMode::Insert;
        app.editor.cursor.line = 0;
        app.editor.cursor.col = 9;
        handle_event(
            &mut app,
            &key_event(KeyCode::Enter, KeyModifiers::NONE),
            &events,
        );
        // Should auto-indent: new line starts with same indentation
        let content = app.current_buffer().unwrap().content.to_string();
        assert!(content.contains("\n    ")); // preserved 4-space indent
    }

    // ── More normal mode tests ─────────────────────────────

    #[test]
    #[allow(non_snake_case)]
    fn test_normal_mode_G_goes_to_bottom() {
        let mut app = make_text_app("a\nb\nc\n");
        let events = sender();
        app.editor.cursor.line = 0;
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('G'), KeyModifiers::NONE),
            &events,
        );
        // Should go to last line
        assert!(app.editor.cursor.line >= 2);
    }

    #[test]
    fn test_normal_mode_home() {
        let mut app = make_text_app("hello");
        let events = sender();
        app.editor.cursor.col = 3;
        handle_event(
            &mut app,
            &key_event(KeyCode::Home, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.editor.cursor.col, 0);
    }

    #[test]
    fn test_normal_mode_end() {
        let mut app = make_text_app("hello");
        let events = sender();
        app.editor.cursor.col = 0;
        handle_event(
            &mut app,
            &key_event(KeyCode::End, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.editor.cursor.col, 5);
    }

    #[test]
    fn test_normal_mode_pageup_pagedown() {
        let mut lines = String::new();
        for i in 0..100 {
            lines.push_str(&format!("line {}\n", i));
        }
        let mut app = make_text_app(&lines);
        let events = sender();
        app.editor.cursor.line = 50;
        handle_event(
            &mut app,
            &key_event(KeyCode::PageUp, KeyModifiers::NONE),
            &events,
        );
        assert!(app.editor.cursor.line < 50);
        let after_pageup = app.editor.cursor.line;
        handle_event(
            &mut app,
            &key_event(KeyCode::PageDown, KeyModifiers::NONE),
            &events,
        );
        assert!(app.editor.cursor.line > after_pageup);
    }

    #[test]
    fn test_normal_mode_esc_clears_search() {
        let mut app = make_text_app("hello");
        let events = sender();
        app.set_search_query("hello".to_string());
        assert!(app.editor.search_active);
        handle_event(
            &mut app,
            &key_event(KeyCode::Esc, KeyModifiers::NONE),
            &events,
        );
        assert!(!app.editor.search_active);
    }

    #[test]
    fn test_normal_mode_o_focuses_sidebar() {
        let mut app = make_text_app("hello");
        let events = sender();
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('o'), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.focused_panel, FocusedPanel::Sidebar);
    }

    #[test]
    fn test_normal_mode_ctrl_right_word_forward() {
        let mut app = make_text_app("hello world");
        let events = sender();
        app.editor.cursor.col = 0;
        handle_event(
            &mut app,
            &key_event(KeyCode::Right, KeyModifiers::CONTROL),
            &events,
        );
        assert!(app.editor.cursor.col > 0);
    }

    #[test]
    fn test_normal_mode_ctrl_left_word_backward() {
        let mut app = make_text_app("hello world");
        let events = sender();
        app.editor.cursor.col = 11;
        handle_event(
            &mut app,
            &key_event(KeyCode::Left, KeyModifiers::CONTROL),
            &events,
        );
        assert!(app.editor.cursor.col < 11);
    }

    // ── Sidebar key tests ──────────────────────────────────

    #[test]
    fn test_sidebar_up_down() {
        let dir = std::env::temp_dir().join("jjed_test_sidebar_updown");
        let _ = std::fs::create_dir_all(&dir);
        std::fs::write(dir.join("a.txt"), "").unwrap();
        std::fs::write(dir.join("b.txt"), "").unwrap();

        let mut app = make_text_app("hi");
        app.workspace.file_tree = crate::project::tree::FileTree::from_dir(&dir);
        app.ui.focused_panel = FocusedPanel::Sidebar;
        app.workspace.tree_selection = 0;
        let events = sender();

        handle_event(
            &mut app,
            &key_event(KeyCode::Down, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.workspace.tree_selection, 1);

        handle_event(
            &mut app,
            &key_event(KeyCode::Up, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.workspace.tree_selection, 0);

        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── Right panel key tests ──────────────────────────────

    #[test]
    fn test_right_panel_up_down() {
        let mut app = make_text_app("hi");
        app.ui.focused_panel = FocusedPanel::RightPanel;
        app.ui.goals.goals = vec![make_goal("a", "a", "t"), make_goal("b", "b", "t")];
        app.ui.goals.selected = 0;
        let events = sender();

        handle_event(
            &mut app,
            &key_event(KeyCode::Down, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.goals.selected, 1);

        handle_event(
            &mut app,
            &key_event(KeyCode::Up, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.goals.selected, 0);
    }

    #[test]
    fn test_right_panel_esc() {
        let mut app = make_text_app("hi");
        app.ui.focused_panel = FocusedPanel::RightPanel;
        let events = sender();
        handle_event(
            &mut app,
            &key_event(KeyCode::Esc, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.focused_panel, FocusedPanel::Editor);
    }

    #[test]
    fn test_right_panel_enter_runs_selected_goal() {
        let mut app = make_text_app("hi");
        attach_test_project(&mut app);
        app.ui.focused_panel = FocusedPanel::RightPanel;
        app.ui.goals.goals = vec![make_goal("fmt", "/usr/bin/printf enter", "Test")];
        let events = sender();

        handle_event(
            &mut app,
            &key_event(KeyCode::Enter, KeyModifiers::NONE),
            &events,
        );

        assert!(app.ui.panel_visible);
        assert_eq!(app.ui.panel_tab, PanelTab::Build);
        assert_eq!(app.jobs.active, Some(crate::event::JobKind::Build));
        assert!(app.jobs.build_output.contains("/usr/bin/printf enter"));
    }

    #[test]
    fn test_right_panel_click_runs_goal() {
        let mut app = make_text_app("hi");
        attach_test_project(&mut app);
        app.ui.right_panel_visible = true;
        app.ui.goals.goals = vec![
            make_goal("clean", "/usr/bin/printf clean", "Build"),
            make_goal("test", "/usr/bin/printf test", "Build"),
        ];
        let events = sender();
        let col = right_panel_left_edge(&app).saturating_add(1);
        let row = row_for_goal(&app, 1);

        handle_event(&mut app, &mouse_event(col, row), &events);

        assert_eq!(app.ui.focused_panel, FocusedPanel::RightPanel);
        assert_eq!(app.ui.goals.selected, 1);
        assert!(app.ui.panel_visible);
        assert_eq!(app.ui.panel_tab, PanelTab::Build);
        assert!(app.jobs.build_output.contains("/usr/bin/printf test"));
    }

    #[test]
    fn test_right_panel_click_header_only_focuses() {
        let mut app = make_text_app("hi");
        attach_test_project(&mut app);
        app.ui.right_panel_visible = true;
        app.ui.goals.goals = vec![make_goal("test", "/usr/bin/printf test", "Build")];
        let events = sender();
        let col = right_panel_left_edge(&app).saturating_add(1);

        handle_event(&mut app, &mouse_event(col, right_panel_top_row()), &events);

        assert_eq!(app.ui.focused_panel, FocusedPanel::RightPanel);
        assert!(!app.ui.panel_visible);
        assert!(app.jobs.active.is_none());
    }

    #[test]
    fn test_right_panel_scroll_changes_selection() {
        let mut app = make_text_app("hi");
        app.ui.right_panel_visible = true;
        app.ui.goals.goals = vec![
            make_goal("a", "a", "Build"),
            make_goal("b", "b", "Build"),
            make_goal("c", "c", "Build"),
            make_goal("d", "d", "Build"),
            make_goal("e", "e", "Build"),
        ];
        let events = sender();
        let col = right_panel_left_edge(&app);
        let row = row_for_goal(&app, 0);

        handle_event(
            &mut app,
            &scroll_event(col, row, MouseEventKind::ScrollDown),
            &events,
        );
        assert_eq!(app.ui.focused_panel, FocusedPanel::RightPanel);
        assert_eq!(app.ui.goals.selected, 3);

        handle_event(
            &mut app,
            &scroll_event(col, row, MouseEventKind::ScrollUp),
            &events,
        );
        assert_eq!(app.ui.goals.selected, 0);
    }

    // ── Command palette key tests ──────────────────────────

    #[test]
    fn test_command_palette_esc_closes() {
        let mut app = make_text_app("hi");
        let events = sender();
        app.ui.command_palette = Some(crate::ui::command_pal::CommandPalette::new(
            crate::ui::command_pal::PaletteMode::Command,
        ));
        app.editor.mode = EditorMode::CommandPalette;
        handle_event(
            &mut app,
            &key_event(KeyCode::Esc, KeyModifiers::NONE),
            &events,
        );
        assert!(app.ui.command_palette.is_none());
        assert_eq!(app.editor.mode, EditorMode::Normal);
    }

    #[test]
    fn test_command_palette_typing() {
        let mut app = make_text_app("hi");
        let events = sender();
        app.ui.command_palette = Some(crate::ui::command_pal::CommandPalette::new(
            crate::ui::command_pal::PaletteMode::Command,
        ));
        app.editor.mode = EditorMode::CommandPalette;
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('u'), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.command_palette.as_ref().unwrap().query, "u");
    }

    #[test]
    fn test_command_palette_backspace() {
        let mut app = make_text_app("hi");
        let events = sender();
        let mut cp = crate::ui::command_pal::CommandPalette::new(
            crate::ui::command_pal::PaletteMode::Command,
        );
        cp.query = "abc".to_string();
        app.ui.command_palette = Some(cp);
        app.editor.mode = EditorMode::CommandPalette;
        handle_event(
            &mut app,
            &key_event(KeyCode::Backspace, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.command_palette.as_ref().unwrap().query, "ab");
    }

    #[test]
    fn test_command_palette_up_down() {
        let mut app = make_text_app("hi");
        let events = sender();
        // Open palette and ensure it has results
        crate::actions::dispatch(
            &mut app,
            crate::actions::Action::OpenCommandPaletteCommands,
            &events,
        );
        let selected = app.ui.command_palette.as_ref().unwrap().selected;
        handle_event(
            &mut app,
            &key_event(KeyCode::Down, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(
            app.ui.command_palette.as_ref().unwrap().selected,
            selected + 1
        );
        handle_event(
            &mut app,
            &key_event(KeyCode::Up, KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.command_palette.as_ref().unwrap().selected, selected);
    }

    // ── Popup handler tests ────────────────────────────────

    #[test]
    fn test_goto_line_popup() {
        let mut app = make_text_app("line1\nline2\nline3\n");
        let events = sender();
        app.ui.popup = Some(crate::ui::popup::Popup::GotoLine {
            input: String::new(),
        });
        // Type "2"
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('2'), KeyModifiers::NONE),
            &events,
        );
        // Press Enter
        handle_event(
            &mut app,
            &key_event(KeyCode::Enter, KeyModifiers::NONE),
            &events,
        );
        assert!(app.ui.popup.is_none());
        assert_eq!(app.editor.cursor.line, 1); // 0-based line 2
    }

    #[test]
    fn test_search_popup() {
        let mut app = make_text_app("hello world hello");
        let events = sender();
        app.ui.popup = Some(crate::ui::popup::Popup::Search {
            input: String::new(),
        });
        // Type "hello"
        for ch in "hello".chars() {
            handle_event(
                &mut app,
                &key_event(KeyCode::Char(ch), KeyModifiers::NONE),
                &events,
            );
        }
        // Press Enter
        handle_event(
            &mut app,
            &key_event(KeyCode::Enter, KeyModifiers::NONE),
            &events,
        );
        assert!(app.ui.popup.is_none());
        assert!(app.editor.search_active);
        assert!(!app.editor.search_matches.is_empty());
    }

    #[test]
    fn test_popup_esc_closes() {
        let mut app = make_text_app("hi");
        let events = sender();
        app.ui.popup = Some(crate::ui::popup::Popup::GotoLine {
            input: String::new(),
        });
        handle_event(
            &mut app,
            &key_event(KeyCode::Esc, KeyModifiers::NONE),
            &events,
        );
        assert!(app.ui.popup.is_none());
    }

    #[test]
    fn test_message_popup_enter_closes() {
        let mut app = make_text_app("hi");
        let events = sender();
        app.ui.popup = Some(crate::ui::popup::Popup::Message {
            title: "Test".to_string(),
            message: "Hello".to_string(),
        });
        handle_event(
            &mut app,
            &key_event(KeyCode::Enter, KeyModifiers::NONE),
            &events,
        );
        assert!(app.ui.popup.is_none());
    }

    #[test]
    fn test_confirm_popup_y_confirms() {
        let mut app = make_app(&[("A.java", true), ("B.java", false)]);
        let events = sender();
        app.ui.popup = Some(crate::ui::popup::Popup::Confirm {
            title: "Close".to_string(),
            message: "Close?".to_string(),
            action: crate::ui::popup::ConfirmAction::CloseTab(0),
        });
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('y'), KeyModifiers::NONE),
            &events,
        );
        assert!(app.ui.popup.is_none());
        assert_eq!(app.editor.buffers.len(), 1);
    }

    #[test]
    fn test_confirm_popup_n_cancels() {
        let mut app = make_app(&[("A.java", true), ("B.java", false)]);
        let events = sender();
        app.ui.popup = Some(crate::ui::popup::Popup::Confirm {
            title: "Close".to_string(),
            message: "Close?".to_string(),
            action: crate::ui::popup::ConfirmAction::CloseTab(0),
        });
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('n'), KeyModifiers::NONE),
            &events,
        );
        assert!(app.ui.popup.is_none());
        assert_eq!(app.editor.buffers.len(), 2); // not closed
    }

    // ── F6 cycle with various panels ───────────────────────

    #[test]
    fn test_f6_cycle_with_right_panel() {
        let mut app = make_text_app("hi");
        let events = sender();
        app.ui.sidebar_visible = false;
        app.ui.right_panel_visible = true;
        app.ui.panel_visible = false;
        app.ui.focused_panel = FocusedPanel::Editor;

        handle_event(
            &mut app,
            &key_event(KeyCode::F(6), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.focused_panel, FocusedPanel::RightPanel);

        handle_event(
            &mut app,
            &key_event(KeyCode::F(6), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.focused_panel, FocusedPanel::Editor);
    }

    #[test]
    fn test_f6_cycle_all_panels() {
        let mut app = make_text_app("hi");
        let events = sender();
        app.ui.sidebar_visible = true;
        app.ui.right_panel_visible = true;
        app.ui.panel_visible = true;
        app.ui.focused_panel = FocusedPanel::Editor;

        handle_event(
            &mut app,
            &key_event(KeyCode::F(6), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.focused_panel, FocusedPanel::Sidebar);

        handle_event(
            &mut app,
            &key_event(KeyCode::F(6), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.focused_panel, FocusedPanel::RightPanel);

        handle_event(
            &mut app,
            &key_event(KeyCode::F(6), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.focused_panel, FocusedPanel::BottomPanel);

        handle_event(
            &mut app,
            &key_event(KeyCode::F(6), KeyModifiers::NONE),
            &events,
        );
        assert_eq!(app.ui.focused_panel, FocusedPanel::Editor);
    }

    // ── Debug keybinding tests ─────────────────────────────

    #[test]
    fn test_shift_f9_starts_debug_no_adapter() {
        let mut app = make_text_app("hi");
        let events = sender();
        // No adapter configured -> popup shown, not active
        assert!(app.config.debug.adapter_cmd.is_none());
        handle_event(
            &mut app,
            &key_event(KeyCode::F(9), KeyModifiers::SHIFT),
            &events,
        );
        assert!(!app.debug.active);
        assert!(matches!(
            app.ui.popup,
            Some(crate::ui::popup::Popup::Message { .. })
        ));
    }

    #[test]
    fn test_ctrl_f2_stops_debug() {
        let mut app = make_text_app("hi");
        let events = sender();
        app.debug.active = true;
        handle_event(
            &mut app,
            &key_event(KeyCode::F(2), KeyModifiers::CONTROL),
            &events,
        );
        assert!(!app.debug.active);
    }

    #[test]
    fn test_ctrl_f8_toggle_breakpoint() {
        let mut app = make_text_app("hello\nworld\n");
        let events = sender();
        app.editor.cursor.line = 1;
        handle_event(
            &mut app,
            &key_event(KeyCode::F(8), KeyModifiers::CONTROL),
            &events,
        );
        assert!(app.current_buffer().unwrap().breakpoints.contains(&1));
        handle_event(
            &mut app,
            &key_event(KeyCode::F(8), KeyModifiers::CONTROL),
            &events,
        );
        assert!(!app.current_buffer().unwrap().breakpoints.contains(&1));
    }

    #[test]
    fn test_f7_step_into_no_session() {
        let mut app = make_text_app("hi");
        let events = sender();
        app.debug.active = true;
        // No worker_tx -> no output written
        handle_event(
            &mut app,
            &key_event(KeyCode::F(7), KeyModifiers::NONE),
            &events,
        );
        assert!(!app.debug.output.contains("Step into"));
    }

    #[test]
    fn test_f8_step_over_no_session() {
        let mut app = make_text_app("hi");
        let events = sender();
        app.debug.active = true;
        // No worker_tx -> no output written
        handle_event(
            &mut app,
            &key_event(KeyCode::F(8), KeyModifiers::NONE),
            &events,
        );
        assert!(!app.debug.output.contains("Step over"));
    }

    #[test]
    fn test_mouse_click_tab_with_sidebar_hidden() {
        let mut app = make_app(&[("A.java", false), ("B.java", false)]);
        app.ui.sidebar_visible = false;
        let events = sender();
        handle_event(&mut app, &mouse_event(11, 1), &events);
        assert_eq!(app.editor.active_buffer, 1);
    }

    #[test]
    fn test_mouse_click_bottom_panel_tab_switches() {
        let mut app = make_text_app("hi");
        app.ui.panel_visible = true;
        let _rx = prime_terminal(&mut app);
        let events = sender();
        let header_row = panel_header_row(&app);
        handle_event(&mut app, &mouse_event(10, header_row), &events);
        assert_eq!(app.ui.focused_panel, FocusedPanel::BottomPanel);
        assert_eq!(app.ui.panel_tab, PanelTab::Terminal);
    }

    #[test]
    fn test_bottom_panel_build_scrolls_with_keys() {
        let mut app = make_text_app("hi");
        app.ui.panel_visible = true;
        app.ui.panel_tab = PanelTab::Build;
        app.ui.focused_panel = FocusedPanel::BottomPanel;
        app.set_panel_height(6);
        app.jobs.build_output = (0..10)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let events = sender();

        handle_event(
            &mut app,
            &key_event(KeyCode::Down, KeyModifiers::NONE),
            &events,
        );
        handle_event(
            &mut app,
            &key_event(KeyCode::PageDown, KeyModifiers::NONE),
            &events,
        );

        assert_eq!(app.ui.build_scroll, 5);

        handle_event(
            &mut app,
            &key_event(KeyCode::End, KeyModifiers::NONE),
            &events,
        );

        assert_eq!(app.ui.build_scroll, 6);
    }

    #[test]
    fn test_bottom_panel_build_scrolls_with_mouse_wheel() {
        let mut app = make_text_app("hi");
        app.ui.panel_visible = true;
        app.ui.panel_tab = PanelTab::Build;
        app.set_panel_height(6);
        app.jobs.build_output = (0..10)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let events = sender();
        let row = panel_header_row(&app).saturating_add(1);

        handle_event(
            &mut app,
            &scroll_event(10, row, MouseEventKind::ScrollDown),
            &events,
        );

        assert_eq!(app.ui.focused_panel, FocusedPanel::BottomPanel);
        assert_eq!(app.ui.build_scroll, 3);
    }

    #[test]
    fn test_mouse_click_editor_positions_cursor() {
        let mut app = make_text_app("hello\nworld\n");
        app.ui.sidebar_visible = false;
        let events = sender();
        handle_event(&mut app, &mouse_event(9, 3), &events);
        assert_eq!(app.ui.focused_panel, FocusedPanel::Editor);
        assert_eq!(app.editor.cursor.line, 1);
        assert_eq!(app.editor.cursor.col, 3);
    }

    #[test]
    fn test_drag_sidebar_resizes_panel() {
        let mut app = make_text_app("hi");
        let events = sender();
        let divider = app.sidebar_width().saturating_sub(1);

        handle_event(&mut app, &mouse_event(divider, 5), &events);
        handle_event(&mut app, &drag_event(30, 5), &events);
        handle_event(&mut app, &mouse_up_event(30, 5), &events);

        assert_eq!(app.sidebar_width(), 30);
        assert_eq!(app.ui.active_resize, None);
    }

    #[test]
    fn test_drag_right_panel_resizes_panel() {
        let mut app = make_text_app("hi");
        app.ui.right_panel_visible = true;
        let events = sender();
        let left_edge = right_panel_left_edge(&app);

        handle_event(&mut app, &mouse_event(left_edge, 5), &events);
        handle_event(&mut app, &drag_event(100, 5), &events);
        handle_event(&mut app, &mouse_up_event(100, 5), &events);

        assert_eq!(app.right_panel_width(), 20);
        assert_eq!(app.ui.active_resize, None);
    }

    #[test]
    fn test_drag_without_explicit_mouse_down_starts_sidebar_resize() {
        let mut app = make_text_app("hi");
        let events = sender();
        let divider = app.sidebar_width().saturating_sub(1);

        handle_event(&mut app, &drag_event(divider, 5), &events);
        handle_event(&mut app, &drag_event(26, 5), &events);

        assert_eq!(app.sidebar_width(), 26);
        assert_eq!(app.ui.active_resize, Some(ResizeTarget::Sidebar));
    }

    #[test]
    fn test_drag_bottom_panel_resizes_panel() {
        let mut app = make_text_app("hi");
        app.ui.panel_visible = true;
        let events = sender();
        let top = panel_top_row(&app);

        handle_event(&mut app, &mouse_event(40, top), &events);
        handle_event(&mut app, &drag_event(40, top.saturating_sub(4)), &events);
        handle_event(
            &mut app,
            &mouse_up_event(40, top.saturating_sub(4)),
            &events,
        );

        assert_eq!(app.panel_height(), 14);
        assert_eq!(app.ui.active_resize, None);
    }

    #[test]
    fn test_keyboard_resize_sidebar() {
        let mut app = make_text_app("hi");
        app.ui.focused_panel = FocusedPanel::Sidebar;
        let events = sender();
        let before = app.sidebar_width();

        handle_event(
            &mut app,
            &key_event(KeyCode::Right, KeyModifiers::ALT | KeyModifiers::SHIFT),
            &events,
        );

        assert_eq!(app.sidebar_width(), before + 2);
    }

    #[test]
    fn test_keyboard_resize_right_panel() {
        let mut app = make_text_app("hi");
        app.ui.right_panel_visible = true;
        app.ui.focused_panel = FocusedPanel::RightPanel;
        let events = sender();
        let before = app.right_panel_width();

        handle_event(
            &mut app,
            &key_event(KeyCode::Left, KeyModifiers::ALT | KeyModifiers::SHIFT),
            &events,
        );

        assert_eq!(app.right_panel_width(), before - 2);
    }

    #[test]
    fn test_keyboard_resize_bottom_panel() {
        let mut app = make_text_app("hi");
        app.ui.panel_visible = true;
        app.ui.focused_panel = FocusedPanel::BottomPanel;
        let events = sender();
        let before = app.panel_height();

        handle_event(
            &mut app,
            &key_event(KeyCode::Up, KeyModifiers::ALT | KeyModifiers::SHIFT),
            &events,
        );

        assert_eq!(app.panel_height(), before + 1);
    }

    #[test]
    fn test_terminal_key_sends_input() {
        let mut app = make_text_app("hi");
        let rx = prime_terminal(&mut app);
        app.ui.focused_panel = FocusedPanel::BottomPanel;
        app.ui.panel_tab = PanelTab::Terminal;
        let events = sender();
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('l'), KeyModifiers::NONE),
            &events,
        );
        assert!(matches!(
            rx.recv().unwrap(),
            crate::terminal::TerminalCommand::Input(bytes) if bytes == vec![b'l']
        ));
    }

    #[test]
    fn test_terminal_alt_right_switches_panel_tab() {
        let mut app = make_text_app("hi");
        let _rx = prime_terminal(&mut app);
        app.ui.focused_panel = FocusedPanel::BottomPanel;
        app.ui.panel_tab = PanelTab::Terminal;
        let events = sender();
        handle_event(
            &mut app,
            &key_event(KeyCode::Right, KeyModifiers::ALT),
            &events,
        );
        assert_eq!(app.ui.panel_tab, PanelTab::Problems);
    }

    #[test]
    fn test_terminal_unsupported_key_is_explicit() {
        let mut app = make_text_app("hi");
        let _rx = prime_terminal(&mut app);
        let events = sender();

        assert_eq!(
            handle_terminal_key(&mut app, KeyModifiers::NONE, KeyCode::Null, &events),
            TerminalKeyResult::Unsupported
        );
    }

    // ── Replace popup tests ────────────────────────────────

    #[test]
    fn test_replace_popup_tab_switches_field() {
        let mut app = make_text_app("hello");
        let events = sender();
        app.ui.popup = Some(crate::ui::popup::Popup::Replace {
            search: String::new(),
            replace: String::new(),
            active_field: 0,
        });
        handle_event(
            &mut app,
            &key_event(KeyCode::Tab, KeyModifiers::NONE),
            &events,
        );
        match &app.ui.popup {
            Some(crate::ui::popup::Popup::Replace { active_field, .. }) => {
                assert_eq!(*active_field, 1);
            }
            _ => panic!("Expected Replace popup"),
        }
    }

    #[test]
    fn test_replace_popup_typing() {
        let mut app = make_text_app("hello");
        let events = sender();
        app.ui.popup = Some(crate::ui::popup::Popup::Replace {
            search: String::new(),
            replace: String::new(),
            active_field: 0,
        });
        handle_event(
            &mut app,
            &key_event(KeyCode::Char('h'), KeyModifiers::NONE),
            &events,
        );
        match &app.ui.popup {
            Some(crate::ui::popup::Popup::Replace { search, .. }) => {
                assert_eq!(search, "h");
            }
            _ => panic!("Expected Replace popup"),
        }
    }
}
