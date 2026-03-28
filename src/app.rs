use std::path::PathBuf;

use crate::config::Config;
use crate::editor::buffer::Buffer;
use crate::editor::cursor::Cursor;
use crate::event::JobKind;
use crate::navigation::NavigationIndex;
use crate::project::tree::FileTree;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorMode {
    Normal,
    Insert,
    #[allow(dead_code)]
    Visual,
    CommandPalette,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusedPanel {
    Editor,
    Sidebar,
    BottomPanel,
    Menu,
    #[allow(dead_code)]
    Tabs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelTab {
    Build,
    Terminal,
    Problems,
}

#[derive(Debug, Clone)]
pub struct SearchMatch {
    pub line: usize,
    pub col: usize,
    pub len: usize,
}

pub struct EditorState {
    pub buffers: Vec<Buffer>,
    pub active_buffer: usize,
    pub cursor: Cursor,
    pub scroll_offset: u16,
    pub mode: EditorMode,
    pub search_query: Option<String>,
    pub search_active: bool,
    pub search_matches: Vec<SearchMatch>,
    pub selected_search_match: Option<usize>,
}

pub struct WorkspaceState {
    pub project: Option<crate::project::detector::ProjectInfo>,
    pub file_tree: FileTree,
    pub tree_selection: usize,
    pub tree_scroll: u16,
    pub navigation: NavigationIndex,
}

pub struct UiState {
    pub focused_panel: FocusedPanel,
    pub panel_visible: bool,
    pub panel_tab: PanelTab,
    pub sidebar_visible: bool,
    pub command_palette: Option<crate::ui::command_pal::CommandPalette>,
    pub popup: Option<crate::ui::popup::Popup>,
    pub menu_state: crate::ui::menubar::MenuState,
    pub running: bool,
    pub screen_width: u16,
    pub screen_height: u16,
}

pub struct JobsState {
    pub build_output: String,
    pub problems: Vec<crate::editor::buffer::Diagnostic>,
    pub active: Option<JobKind>,
}

pub struct App {
    pub editor: EditorState,
    pub workspace: WorkspaceState,
    pub ui: UiState,
    pub jobs: JobsState,
    pub config: Config,
    pub recent_projects: Vec<PathBuf>,
}

impl App {
    pub fn new() -> Self {
        Self {
            editor: EditorState {
                buffers: Vec::new(),
                active_buffer: 0,
                cursor: Cursor::default(),
                scroll_offset: 0,
                mode: EditorMode::Normal,
                search_query: None,
                search_active: false,
                search_matches: Vec::new(),
                selected_search_match: None,
            },
            workspace: WorkspaceState {
                project: None,
                file_tree: FileTree::new(),
                tree_selection: 0,
                tree_scroll: 0,
                navigation: NavigationIndex::default(),
            },
            ui: UiState {
                focused_panel: FocusedPanel::Editor,
                panel_visible: false,
                panel_tab: PanelTab::Build,
                sidebar_visible: true,
                command_palette: None,
                popup: None,
                menu_state: crate::ui::menubar::MenuState::default(),
                running: true,
                screen_width: 120,
                screen_height: 40,
            },
            jobs: JobsState {
                build_output: String::new(),
                problems: Vec::new(),
                active: None,
            },
            config: Config::default(),
            recent_projects: crate::recent::load(),
        }
    }

    pub fn open_file(&mut self, path: PathBuf) {
        // Check if already open
        for (i, buf) in self.editor.buffers.iter().enumerate() {
            if buf.path.as_ref() == Some(&path) {
                self.editor.active_buffer = i;
                self.editor.cursor = Cursor::default();
                self.editor.scroll_offset = 0;
                self.refresh_search_matches();
                return;
            }
        }

        match Buffer::from_file(&path) {
            Ok(buffer) => {
                self.editor.buffers.push(buffer);
                self.editor.active_buffer = self.editor.buffers.len() - 1;
                self.editor.cursor = Cursor::default();
                self.editor.scroll_offset = 0;
                self.refresh_search_matches();
            }
            Err(e) => {
                self.ui.popup = Some(crate::ui::popup::Popup::Message {
                    title: "Error".to_string(),
                    message: format!("Failed to open file: {}", e),
                });
            }
        }
    }

    pub fn save_current(&mut self) -> Result<(), String> {
        if let Some(buf) = self.editor.buffers.get(self.editor.active_buffer) {
            let path = buf.path.clone();
            let content = buf.content.to_string();
            if let Some(p) = path {
                std::fs::write(&p, &content).map_err(|e| format!("Save failed: {}", e))?;
                if let Some(buf) = self.editor.buffers.get_mut(self.editor.active_buffer) {
                    buf.modified = false;
                }
            }
        }
        Ok(())
    }

    pub fn close_current_tab(&mut self) {
        if self.editor.buffers.is_empty() {
            return;
        }
        let idx = self.editor.active_buffer;
        let modified = self.editor.buffers.get(idx).map(|b| b.modified).unwrap_or(false);

        if modified {
            self.ui.popup = Some(crate::ui::popup::Popup::Confirm {
                title: "Close".to_string(),
                message: "File has unsaved changes. Close anyway?".to_string(),
                action: crate::ui::popup::ConfirmAction::CloseTab(idx),
            });
        } else {
            self.force_close_tab(idx);
        }
    }

    pub fn force_close_tab(&mut self, idx: usize) {
        if idx < self.editor.buffers.len() {
            self.editor.buffers.remove(idx);
            if self.editor.active_buffer >= self.editor.buffers.len() && !self.editor.buffers.is_empty() {
                self.editor.active_buffer = self.editor.buffers.len() - 1;
            }
            self.editor.cursor = Cursor::default();
            self.editor.scroll_offset = 0;
        }
    }

    pub fn close_tab_at(&mut self, idx: usize) {
        if idx >= self.editor.buffers.len() {
            return;
        }
        let modified = self.editor.buffers[idx].modified;
        if modified {
            self.ui.popup = Some(crate::ui::popup::Popup::Confirm {
                title: "Close".to_string(),
                message: "File has unsaved changes. Close anyway?".to_string(),
                action: crate::ui::popup::ConfirmAction::CloseTab(idx),
            });
        } else {
            self.force_close_tab(idx);
        }
    }

    pub fn next_tab(&mut self) {
        if self.editor.buffers.len() > 1 {
            self.editor.active_buffer = (self.editor.active_buffer + 1) % self.editor.buffers.len();
            self.editor.cursor = Cursor::default();
            self.editor.scroll_offset = 0;
            self.refresh_search_matches();
        }
    }

    #[allow(dead_code)]
    pub fn prev_tab(&mut self) {
        if self.editor.buffers.len() > 1 {
            self.editor.active_buffer = if self.editor.active_buffer == 0 {
                self.editor.buffers.len() - 1
            } else {
                self.editor.active_buffer - 1
            };
            self.editor.cursor = Cursor::default();
            self.editor.scroll_offset = 0;
            self.refresh_search_matches();
        }
    }

    pub fn current_buffer(&self) -> Option<&Buffer> {
        self.editor.buffers.get(self.editor.active_buffer)
    }

    pub fn current_buffer_mut(&mut self) -> Option<&mut Buffer> {
        self.editor.buffers.get_mut(self.editor.active_buffer)
    }

    pub fn set_project_dir(&mut self, dir: PathBuf) {
        self.workspace.project = crate::project::detector::detect_project(&dir);
        self.workspace.file_tree = FileTree::from_dir(&dir);
        self.workspace.navigation = NavigationIndex::build(&dir);
        self.workspace.tree_selection = 0;
        self.workspace.tree_scroll = 0;
        crate::recent::add(&mut self.recent_projects, dir);
        crate::recent::save(&self.recent_projects);
    }

    pub fn open_file_at(&mut self, path: PathBuf, line: usize, col: usize) {
        self.open_file(path);
        self.editor.cursor.line = line;
        self.editor.cursor.col = col;
        self.clamp_cursor();
        self.reveal_cursor();
    }

    pub fn set_screen_size(&mut self, width: u16, height: u16) {
        self.ui.screen_width = width;
        self.ui.screen_height = height;
    }

    pub fn sidebar_width(&self) -> u16 {
        self.config.layout.sidebar_width
    }

    pub fn panel_height(&self) -> u16 {
        if self.ui.panel_visible {
            self.config.layout.panel_height
        } else {
            0
        }
    }

    pub fn main_area_height(&self) -> u16 {
        self.ui
            .screen_height
            .saturating_sub(1)
            .saturating_sub(1)
            .saturating_sub(self.panel_height())
    }

    pub fn editor_view_height(&self) -> usize {
        self.main_area_height().saturating_sub(1) as usize
    }

    pub fn tree_view_height(&self) -> usize {
        self.main_area_height().saturating_sub(1) as usize
    }

    pub fn set_search_query(&mut self, query: String) {
        if query.trim().is_empty() {
            self.clear_search();
            return;
        }

        self.editor.search_query = Some(query);
        self.editor.search_active = true;
        self.refresh_search_matches();
        self.jump_to_search_match(true);
    }

    pub fn clear_search(&mut self) {
        self.editor.search_query = None;
        self.editor.search_active = false;
        self.editor.search_matches.clear();
        self.editor.selected_search_match = None;
    }

    pub fn refresh_search_matches(&mut self) {
        let query = match self.editor.search_query.clone() {
            Some(query) if !query.is_empty() => query,
            _ => {
                self.editor.search_matches.clear();
                self.editor.selected_search_match = None;
                return;
            }
        };

        let matches = if let Some(buffer) = self.current_buffer() {
            collect_search_matches(buffer, &query)
        } else {
            Vec::new()
        };

        self.editor.search_matches = matches;
        if self.editor.search_matches.is_empty() {
            self.editor.selected_search_match = None;
        } else if let Some(selected) = self.editor.selected_search_match {
            if selected >= self.editor.search_matches.len() {
                self.editor.selected_search_match = Some(0);
            }
        }
    }

    pub fn jump_to_search_match(&mut self, forward: bool) {
        if self.editor.search_matches.is_empty() {
            self.refresh_search_matches();
        }
        if self.editor.search_matches.is_empty() {
            return;
        }

        let next_index = if let Some(selected) = self.editor.selected_search_match {
            if forward {
                (selected + 1) % self.editor.search_matches.len()
            } else if selected == 0 {
                self.editor.search_matches.len() - 1
            } else {
                selected - 1
            }
        } else {
            find_search_index_from_cursor(
                &self.editor.search_matches,
                self.editor.cursor.line,
                self.editor.cursor.col,
                forward,
            )
        };

        self.select_search_match(next_index);
    }

    pub fn reveal_cursor(&mut self) {
        self.clamp_cursor();
        let visible_height = self.editor_view_height().max(1);
        let cursor_line = self.editor.cursor.line;
        let scroll = self.editor.scroll_offset as usize;

        if cursor_line < scroll {
            self.editor.scroll_offset = cursor_line as u16;
        } else if cursor_line >= scroll + visible_height {
            self.editor.scroll_offset = cursor_line
                .saturating_sub(visible_height)
                .saturating_add(self.config.layout.scroll_margin)
                as u16;
        }
    }

    fn clamp_cursor(&mut self) {
        let line = self.editor.cursor.line;
        let col = self.editor.cursor.col;
        if let Some(buffer) = self.current_buffer() {
            let max_line = buffer.line_count().saturating_sub(1);
            let next_line = line.min(max_line);
            let line_len = buffer.line_len(next_line);
            self.editor.cursor.line = next_line;
            self.editor.cursor.col = col.min(line_len);
            self.editor.cursor.preferred_col = self.editor.cursor.col;
        } else {
            self.editor.cursor = Cursor::default();
        }
    }

    fn select_search_match(&mut self, idx: usize) {
        if let Some(search_match) = self.editor.search_matches.get(idx).cloned() {
            self.editor.selected_search_match = Some(idx);
            self.editor.cursor.line = search_match.line;
            self.editor.cursor.col = search_match.col;
            self.editor.cursor.preferred_col = search_match.col;
            self.reveal_cursor();
        }
    }
}

fn collect_search_matches(buffer: &Buffer, query: &str) -> Vec<SearchMatch> {
    let mut matches = Vec::new();
    let query_lower = query.to_lowercase();
    let query_chars = query.chars().count();

    for line_idx in 0..buffer.line_count() {
        let line = buffer.line(line_idx).to_string();
        let line_trimmed = line.trim_end_matches('\n');
        let line_lower = line_trimmed.to_lowercase();
        let mut start_byte = 0usize;

        while start_byte <= line_lower.len() {
            let Some(rel_idx) = line_lower[start_byte..].find(&query_lower) else {
                break;
            };
            let byte_idx = start_byte + rel_idx;
            let col = line_trimmed[..byte_idx].chars().count();
            matches.push(SearchMatch {
                line: line_idx,
                col,
                len: query_chars,
            });
            start_byte = byte_idx.saturating_add(query_lower.len());
        }
    }

    matches
}

fn find_search_index_from_cursor(
    matches: &[SearchMatch],
    line: usize,
    col: usize,
    forward: bool,
) -> usize {
    if forward {
        matches
            .iter()
            .position(|item| item.line > line || (item.line == line && item.col >= col))
            .unwrap_or(0)
    } else {
        matches
            .iter()
            .rposition(|item| item.line < line || (item.line == line && item.col <= col))
            .unwrap_or(matches.len().saturating_sub(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::buffer::Buffer;

    fn make_buffer(name: &str, modified: bool) -> Buffer {
        let mut buf = Buffer::new();
        buf.path = Some(PathBuf::from(name));
        buf.modified = modified;
        buf
    }

    fn make_app(names: &[&str]) -> App {
        let mut app = App::new();
        for name in names {
            app.editor.buffers.push(make_buffer(name, false));
        }
        app
    }

    // ── force_close_tab ──────────────────────────────────────

    #[test]
    fn test_force_close_tab_middle() {
        let mut app = make_app(&["A.java", "B.java", "C.java"]);
        app.editor.active_buffer = 1;
        app.force_close_tab(1);
        assert_eq!(app.editor.buffers.len(), 2);
        assert_eq!(app.editor.buffers[0].filename(), "A.java");
        assert_eq!(app.editor.buffers[1].filename(), "C.java");
    }

    #[test]
    fn test_force_close_tab_last_adjusts_active() {
        let mut app = make_app(&["A.java", "B.java"]);
        app.editor.active_buffer = 1;
        app.force_close_tab(1);
        assert_eq!(app.editor.buffers.len(), 1);
        assert_eq!(app.editor.active_buffer, 0);
    }

    #[test]
    fn test_force_close_tab_only_buffer() {
        let mut app = make_app(&["A.java"]);
        app.force_close_tab(0);
        assert!(app.editor.buffers.is_empty());
    }

    #[test]
    fn test_force_close_tab_out_of_bounds() {
        let mut app = make_app(&["A.java"]);
        app.force_close_tab(5);
        assert_eq!(app.editor.buffers.len(), 1);
    }

    // ── close_tab_at ─────────────────────────────────────────

    #[test]
    fn test_close_tab_at_unmodified() {
        let mut app = make_app(&["A.java", "B.java"]);
        app.close_tab_at(0);
        assert_eq!(app.editor.buffers.len(), 1);
        assert_eq!(app.editor.buffers[0].filename(), "B.java");
        assert!(app.ui.popup.is_none());
    }

    #[test]
    fn test_close_tab_at_modified_shows_confirm() {
        let mut app = make_app(&["A.java", "B.java"]);
        app.editor.buffers[1].modified = true;
        app.close_tab_at(1);
        // Buffer not removed yet — confirm dialog shown
        assert_eq!(app.editor.buffers.len(), 2);
        assert!(app.ui.popup.is_some());
    }

    #[test]
    fn test_close_tab_at_out_of_bounds() {
        let mut app = make_app(&["A.java"]);
        app.close_tab_at(10);
        assert_eq!(app.editor.buffers.len(), 1);
        assert!(app.ui.popup.is_none());
    }
}
