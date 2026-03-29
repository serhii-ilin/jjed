use std::path::PathBuf;

use crate::config::Config;
use crate::editor::buffer::Buffer;
use crate::editor::cursor::Cursor;
use crate::event::JobKind;
use crate::navigation::NavigationIndex;
use crate::project::tree::FileTree;
use crate::terminal::TerminalState;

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
    RightPanel,
    Menu,
    #[allow(dead_code)]
    Tabs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelTab {
    Build,
    Terminal,
    Problems,
    Debug,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeTarget {
    Sidebar,
    RightPanel,
    BottomPanel,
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
    pub clipboard: String,
}

pub struct WorkspaceState {
    pub project: Option<crate::project::detector::ProjectInfo>,
    pub file_tree: FileTree,
    pub tree_selection: usize,
    pub tree_scroll: u16,
    pub navigation: NavigationIndex,
}

pub struct GoalEntry {
    pub label: String,
    pub command: String,
    pub category: String,
}

pub struct GoalsState {
    pub goals: Vec<GoalEntry>,
    pub selected: usize,
    pub scroll: u16,
}

pub struct UiState {
    pub focused_panel: FocusedPanel,
    pub panel_visible: bool,
    pub panel_tab: PanelTab,
    pub build_scroll: u16,
    pub problems_scroll: u16,
    pub debug_scroll: u16,
    pub sidebar_visible: bool,
    pub sidebar_width: u16,
    pub right_panel_visible: bool,
    pub right_panel_width: u16,
    pub panel_height: u16,
    pub command_palette: Option<crate::ui::command_pal::CommandPalette>,
    pub popup: Option<crate::ui::popup::Popup>,
    pub menu_state: crate::ui::menubar::MenuState,
    pub running: bool,
    pub screen_width: u16,
    pub screen_height: u16,
    pub goals: GoalsState,
    pub active_resize: Option<ResizeTarget>,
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
    pub debug: crate::debug::state::DebugState,
    pub terminal: TerminalState,
}

impl App {
    pub fn new() -> Self {
        let config = Config::default();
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
                clipboard: String::new(),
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
                build_scroll: 0,
                problems_scroll: 0,
                debug_scroll: 0,
                sidebar_visible: true,
                sidebar_width: config.layout.sidebar_width,
                right_panel_visible: false,
                right_panel_width: 28,
                panel_height: config.layout.panel_height,
                command_palette: None,
                popup: None,
                menu_state: crate::ui::menubar::MenuState::default(),
                running: true,
                screen_width: 120,
                screen_height: 40,
                goals: GoalsState {
                    goals: Vec::new(),
                    selected: 0,
                    scroll: 0,
                },
                active_resize: None,
            },
            jobs: JobsState {
                build_output: String::new(),
                problems: Vec::new(),
                active: None,
            },
            config,
            recent_projects: crate::recent::load(),
            debug: crate::debug::state::DebugState::default(),
            terminal: TerminalState::default(),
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
        let modified = self
            .editor
            .buffers
            .get(idx)
            .map(|b| b.modified)
            .unwrap_or(false);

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
            if self.editor.active_buffer >= self.editor.buffers.len()
                && !self.editor.buffers.is_empty()
            {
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
        self.refresh_goals();
        crate::recent::add(&mut self.recent_projects, dir);
        crate::recent::save(&self.recent_projects);
    }

    pub fn refresh_goals(&mut self) {
        use crate::project::detector::BuildSystem;
        let mut goals = Vec::new();
        if let Some(project) = &self.workspace.project {
            let dir = &project.root_dir;
            match project.build_system {
                BuildSystem::Maven => {
                    for (label, cmd) in &[
                        ("clean", "mvn clean"),
                        ("compile", "mvn compile"),
                        ("test", "mvn test"),
                        ("package", "mvn package"),
                        ("install", "mvn install"),
                        ("spring-boot:run", "mvn spring-boot:run"),
                    ] {
                        goals.push(GoalEntry {
                            label: label.to_string(),
                            command: cmd.to_string(),
                            category: "Maven".to_string(),
                        });
                    }
                }
                BuildSystem::Gradle => {
                    for (label, cmd) in &[
                        ("build", "./gradlew build"),
                        ("clean", "./gradlew clean"),
                        ("test", "./gradlew test"),
                        ("bootRun", "./gradlew bootRun"),
                        ("assemble", "./gradlew assemble"),
                    ] {
                        goals.push(GoalEntry {
                            label: label.to_string(),
                            command: cmd.to_string(),
                            category: "Gradle".to_string(),
                        });
                    }
                }
                BuildSystem::Cargo => {
                    for (label, cmd) in crate::project::cargo_build::list_goals(dir) {
                        goals.push(GoalEntry {
                            label,
                            command: cmd,
                            category: "Cargo".to_string(),
                        });
                    }
                }
                BuildSystem::Npm => {
                    for (label, cmd) in crate::project::npm::list_goals(dir) {
                        goals.push(GoalEntry {
                            label,
                            command: cmd,
                            category: "npm".to_string(),
                        });
                    }
                }
                BuildSystem::Make => {
                    for (label, cmd) in crate::project::make::list_goals(dir) {
                        goals.push(GoalEntry {
                            label,
                            command: cmd,
                            category: "Make".to_string(),
                        });
                    }
                }
                BuildSystem::None => {}
            }
        }
        self.ui.goals = GoalsState {
            goals,
            selected: 0,
            scroll: 0,
        };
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
        self.terminal
            .resize(self.terminal_view_width(), self.terminal_view_height());
    }

    pub fn sidebar_width(&self) -> u16 {
        self.clamped_side_panel_widths().0
    }

    pub fn right_panel_width(&self) -> u16 {
        self.clamped_side_panel_widths().1
    }

    pub fn panel_height(&self) -> u16 {
        if self.ui.panel_visible {
            clamp_dimension(
                self.ui.panel_height,
                self.min_panel_height(),
                self.max_panel_height(),
            )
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

    pub fn terminal_view_width(&self) -> u16 {
        self.ui.screen_width.max(1)
    }

    pub fn terminal_view_height(&self) -> u16 {
        self.panel_height().saturating_sub(2).max(1)
    }

    pub fn panel_content_height(&self) -> usize {
        self.panel_height().saturating_sub(2).max(1) as usize
    }

    pub fn active_panel_scroll(&self) -> u16 {
        match self.ui.panel_tab {
            PanelTab::Build => self.ui.build_scroll,
            PanelTab::Problems => self.ui.problems_scroll,
            PanelTab::Debug => self.ui.debug_scroll,
            PanelTab::Terminal => 0,
        }
    }

    pub fn scroll_active_panel_by(&mut self, delta: isize) {
        let max = self.active_panel_max_scroll() as isize;
        let next = (self.active_panel_scroll() as isize + delta).clamp(0, max) as u16;
        self.set_active_panel_scroll(next);
    }

    pub fn scroll_active_panel_to_start(&mut self) {
        self.set_active_panel_scroll(0);
    }

    pub fn scroll_active_panel_to_end(&mut self) {
        self.set_active_panel_scroll(self.active_panel_max_scroll());
    }

    fn set_active_panel_scroll(&mut self, scroll: u16) {
        let clamped = scroll.min(self.active_panel_max_scroll());
        match self.ui.panel_tab {
            PanelTab::Build => self.ui.build_scroll = clamped,
            PanelTab::Problems => self.ui.problems_scroll = clamped,
            PanelTab::Debug => self.ui.debug_scroll = clamped,
            PanelTab::Terminal => {}
        }
    }

    fn active_panel_max_scroll(&self) -> u16 {
        self.panel_content_line_count(self.ui.panel_tab)
            .saturating_sub(self.panel_content_height())
            .min(u16::MAX as usize) as u16
    }

    fn panel_content_line_count(&self, tab: PanelTab) -> usize {
        match tab {
            PanelTab::Build => text_line_count(&self.jobs.build_output),
            PanelTab::Problems => {
                if self.jobs.problems.is_empty() {
                    1
                } else {
                    self.jobs.problems.len()
                }
            }
            PanelTab::Debug => {
                if !self.debug.active && self.debug.output.is_empty() {
                    1
                } else {
                    let mut count = 1;
                    if !self.debug.stack_frames.is_empty() {
                        count += 2 + self.debug.stack_frames.len();
                    }
                    if !self.debug.variables.is_empty() {
                        count += 2 + self.debug.variables.len();
                    }
                    if !self.debug.output.is_empty() {
                        count += 2 + text_line_count(&self.debug.output);
                    }
                    count
                }
            }
            PanelTab::Terminal => self.terminal_view_height() as usize,
        }
    }

    pub fn ensure_terminal(&mut self, events: &crate::event::EventSender) -> Result<(), String> {
        let workdir = self
            .workspace
            .project
            .as_ref()
            .map(|project| project.root_dir.as_path());
        self.terminal.ensure_started(
            self.terminal_view_width(),
            self.terminal_view_height(),
            workdir,
            events,
        )
    }

    pub fn set_sidebar_width(&mut self, width: u16) {
        self.ui.sidebar_width = clamp_dimension(
            width,
            self.min_sidebar_width(),
            self.max_sidebar_width_preference(),
        );
    }

    pub fn set_right_panel_width(&mut self, width: u16) {
        self.ui.right_panel_width = clamp_dimension(
            width,
            self.min_right_panel_width(),
            self.max_right_panel_width_preference(),
        );
    }

    pub fn set_panel_height(&mut self, height: u16) {
        self.ui.panel_height =
            clamp_dimension(height, self.min_panel_height(), self.max_panel_height());
        self.terminal
            .resize(self.terminal_view_width(), self.terminal_view_height());
    }

    fn min_sidebar_width(&self) -> u16 {
        16
    }

    fn max_sidebar_width_preference(&self) -> u16 {
        self.ui
            .screen_width
            .saturating_sub(if self.ui.right_panel_visible {
                self.min_right_panel_width()
            } else {
                0
            })
            .saturating_sub(24)
            .max(self.min_sidebar_width())
    }

    fn min_right_panel_width(&self) -> u16 {
        20
    }

    fn max_right_panel_width_preference(&self) -> u16 {
        self.ui
            .screen_width
            .saturating_sub(if self.ui.sidebar_visible {
                self.min_sidebar_width()
            } else {
                0
            })
            .saturating_sub(24)
            .max(self.min_right_panel_width())
    }

    fn min_panel_height(&self) -> u16 {
        5
    }

    fn max_panel_height(&self) -> u16 {
        self.ui
            .screen_height
            .saturating_sub(1)
            .saturating_sub(1)
            .saturating_sub(6)
            .max(4)
    }

    fn clamped_side_panel_widths(&self) -> (u16, u16) {
        let sidebar_min = if self.ui.sidebar_visible {
            self.min_sidebar_width()
        } else {
            0
        };
        let right_min = if self.ui.right_panel_visible {
            self.min_right_panel_width()
        } else {
            0
        };
        let available = self.ui.screen_width.saturating_sub(24);

        let mut sidebar = if self.ui.sidebar_visible {
            clamp_dimension(
                self.ui.sidebar_width,
                sidebar_min,
                self.max_sidebar_width_preference(),
            )
        } else {
            0
        };
        let mut right = if self.ui.right_panel_visible {
            clamp_dimension(
                self.ui.right_panel_width,
                right_min,
                self.max_right_panel_width_preference(),
            )
        } else {
            0
        };

        if sidebar.saturating_add(right) > available {
            let overflow = sidebar.saturating_add(right).saturating_sub(available);
            let right_slack = right.saturating_sub(right_min);
            let shrink_right = overflow.min(right_slack);
            right = right.saturating_sub(shrink_right);

            let remaining = sidebar.saturating_add(right).saturating_sub(available);
            let sidebar_slack = sidebar.saturating_sub(sidebar_min);
            sidebar = sidebar.saturating_sub(remaining.min(sidebar_slack));
        }

        (sidebar, right)
    }

    pub fn undo(&mut self) {
        use crate::editor::history::EditKind;
        let idx = self.editor.active_buffer;
        let op = if let Some(buf) = self.editor.buffers.get_mut(idx) {
            buf.history.pop_undo()
        } else {
            None
        };
        if let Some(op) = op {
            let line = op.line;
            let col = op.col;
            match &op.kind {
                EditKind::InsertChar { .. } => {
                    if let Some(buf) = self.editor.buffers.get_mut(idx) {
                        buf.raw_delete_char(line, col);
                    }
                    self.editor.cursor.line = line;
                    self.editor.cursor.col = col;
                }
                EditKind::DeleteChar { ch } => {
                    let ch = *ch;
                    if let Some(buf) = self.editor.buffers.get_mut(idx) {
                        buf.raw_insert_char(line, col, ch);
                    }
                    self.editor.cursor.line = line;
                    self.editor.cursor.col = col;
                }
                EditKind::InsertStr { text } => {
                    let char_count = text.chars().count();
                    if let Some(buf) = self.editor.buffers.get_mut(idx) {
                        buf.raw_delete_range_by_chars(line, col, char_count);
                    }
                    self.editor.cursor.line = line;
                    self.editor.cursor.col = col;
                }
                EditKind::DeleteStr { text } => {
                    let text = text.clone();
                    if let Some(buf) = self.editor.buffers.get_mut(idx) {
                        buf.raw_insert_str(line, col, &text);
                    }
                    self.editor.cursor.line = line;
                    self.editor.cursor.col = col;
                }
                EditKind::InsertNewline => {
                    if let Some(buf) = self.editor.buffers.get_mut(idx) {
                        buf.raw_delete_char(line, col);
                    }
                    self.editor.cursor.line = line;
                    self.editor.cursor.col = col;
                }
                EditKind::DeleteNewline => {
                    if let Some(buf) = self.editor.buffers.get_mut(idx) {
                        buf.raw_insert_char(line, col, '\n');
                    }
                    self.editor.cursor.line = line;
                    self.editor.cursor.col = col;
                }
                EditKind::ReplaceAll { old, .. } => {
                    let old = old.clone();
                    if let Some(buf) = self.editor.buffers.get_mut(idx) {
                        buf.content = ropey::Rope::from_str(&old);
                        buf.modified = true;
                        buf.parse_tree();
                    }
                    self.editor.cursor.line = 0;
                    self.editor.cursor.col = 0;
                }
                EditKind::ReplaceRange { old, new } => {
                    let new = new.clone();
                    let old = old.clone();
                    if let Some(buf) = self.editor.buffers.get_mut(idx) {
                        let start = buf.line_col_to_char(line, col);
                        let end = start + new.chars().count();
                        if end <= buf.content.len_chars() {
                            buf.content.remove(start..end);
                            buf.content.insert(start, &old);
                            buf.modified = true;
                            buf.parse_tree();
                        }
                    }
                    self.editor.cursor.line = line;
                    self.editor.cursor.col = col;
                }
            }
            if let Some(buf) = self.editor.buffers.get_mut(idx) {
                buf.history.push_redo(op);
            }
            self.refresh_search_matches();
            self.reveal_cursor();
        }
    }

    pub fn redo(&mut self) {
        use crate::editor::history::EditKind;
        let idx = self.editor.active_buffer;
        let op = if let Some(buf) = self.editor.buffers.get_mut(idx) {
            buf.history.pop_redo()
        } else {
            None
        };
        if let Some(op) = op {
            let line = op.line;
            let col = op.col;
            match &op.kind {
                EditKind::InsertChar { ch } => {
                    let ch = *ch;
                    if let Some(buf) = self.editor.buffers.get_mut(idx) {
                        buf.raw_insert_char(line, col, ch);
                    }
                    self.editor.cursor.line = line;
                    self.editor.cursor.col = col + 1;
                }
                EditKind::DeleteChar { .. } | EditKind::DeleteNewline => {
                    if let Some(buf) = self.editor.buffers.get_mut(idx) {
                        buf.raw_delete_char(line, col);
                    }
                    self.editor.cursor.line = line;
                    self.editor.cursor.col = col;
                }
                EditKind::InsertStr { text } => {
                    let text = text.clone();
                    let char_count = text.chars().count();
                    if let Some(buf) = self.editor.buffers.get_mut(idx) {
                        buf.raw_insert_str(line, col, &text);
                    }
                    self.editor.cursor.line = line;
                    self.editor.cursor.col = col + char_count;
                }
                EditKind::DeleteStr { text } => {
                    let char_count = text.chars().count();
                    if let Some(buf) = self.editor.buffers.get_mut(idx) {
                        buf.raw_delete_range_by_chars(line, col, char_count);
                    }
                    self.editor.cursor.line = line;
                    self.editor.cursor.col = col;
                }
                EditKind::InsertNewline => {
                    if let Some(buf) = self.editor.buffers.get_mut(idx) {
                        buf.raw_insert_char(line, col, '\n');
                    }
                    self.editor.cursor.line = line + 1;
                    self.editor.cursor.col = 0;
                }
                EditKind::ReplaceAll { new, .. } => {
                    let new = new.clone();
                    if let Some(buf) = self.editor.buffers.get_mut(idx) {
                        buf.content = ropey::Rope::from_str(&new);
                        buf.modified = true;
                        buf.parse_tree();
                    }
                    self.editor.cursor.line = 0;
                    self.editor.cursor.col = 0;
                }
                EditKind::ReplaceRange { old, new } => {
                    let old = old.clone();
                    let new = new.clone();
                    if let Some(buf) = self.editor.buffers.get_mut(idx) {
                        let start = buf.line_col_to_char(line, col);
                        let end = start + old.chars().count();
                        if end <= buf.content.len_chars() {
                            buf.content.remove(start..end);
                            buf.content.insert(start, &new);
                            buf.modified = true;
                            buf.parse_tree();
                        }
                    }
                    self.editor.cursor.line = line;
                    self.editor.cursor.col = col;
                }
            }
            // Re-add to undo stack without clearing redo (raw push)
            if let Some(buf) = self.editor.buffers.get_mut(idx) {
                buf.history.raw_push_undo(op);
            }
            self.refresh_search_matches();
            self.reveal_cursor();
        }
    }

    pub fn copy_line(&mut self) {
        let line = self.editor.cursor.line;
        if let Some(buf) = self.current_buffer() {
            let line_text = buf.line(line).to_string();
            self.editor.clipboard = line_text;
        }
    }

    pub fn cut_line(&mut self) {
        let line = self.editor.cursor.line;
        if let Some(buf) = self.current_buffer() {
            let line_text = buf.line(line).to_string();
            self.editor.clipboard = line_text;
        }
        // Now delete the line
        if let Some(buf) = self.current_buffer_mut() {
            if buf.line_count() > 0 && line < buf.line_count() {
                let line_start = buf.content.line_to_char(line);
                let line_end = if line + 1 < buf.line_count() {
                    buf.content.line_to_char(line + 1)
                } else {
                    buf.content.len_chars()
                };
                if line_start < line_end {
                    let text: String = buf.content.slice(line_start..line_end).to_string();
                    buf.history.push(crate::editor::history::EditOperation {
                        kind: crate::editor::history::EditKind::DeleteStr { text },
                        line,
                        col: 0,
                    });
                    buf.content.remove(line_start..line_end);
                    buf.modified = true;
                    buf.parse_tree();
                }
                let total = buf.line_count();
                if line >= total && total > 0 {
                    self.editor.cursor.line = total - 1;
                }
            }
        }
        self.editor.cursor.col = 0;
        self.refresh_search_matches();
    }

    pub fn paste(&mut self) {
        if self.editor.clipboard.is_empty() {
            return;
        }
        let text = self.editor.clipboard.clone();
        let line = self.editor.cursor.line;
        let col = self.editor.cursor.col;
        if let Some(buf) = self.current_buffer_mut() {
            buf.insert_str(line, col, &text);
        }
        let char_count = text.chars().count();
        // Move cursor past the pasted text
        let lines_in_paste = text.lines().count();
        if lines_in_paste > 1 {
            self.editor.cursor.line = line + lines_in_paste - 1;
        }
        if !text.contains('\n') {
            self.editor.cursor.col = col + char_count;
        }
        self.refresh_search_matches();
        self.reveal_cursor();
    }

    pub fn replace_current_match(&mut self, replacement: &str) -> bool {
        if let Some(idx) = self.editor.selected_search_match {
            if let Some(search_match) = self.editor.search_matches.get(idx).cloned() {
                let line = search_match.line;
                let col = search_match.col;
                let len = search_match.len;
                if let Some(buf) = self.current_buffer_mut() {
                    let start = buf.line_col_to_char(line, col);
                    let end = start + len;
                    if end <= buf.content.len_chars() {
                        let old_text: String = buf.content.slice(start..end).to_string();
                        // Record as a single-range replace (not full-buffer ReplaceAll)
                        buf.content.remove(start..end);
                        buf.content.insert(start, replacement);
                        buf.history.push(crate::editor::history::EditOperation {
                            kind: crate::editor::history::EditKind::ReplaceRange {
                                old: old_text,
                                new: replacement.to_string(),
                            },
                            line,
                            col,
                        });
                        buf.modified = true;
                        buf.parse_tree();
                    }
                }
                self.refresh_search_matches();
                self.jump_to_search_match(true);
                return true;
            }
        }
        false
    }

    pub fn replace_all(&mut self, search: &str, replacement: &str) -> usize {
        if search.is_empty() {
            return 0;
        }
        let mut count = 0;
        if let Some(buf) = self.current_buffer_mut() {
            let content = buf.content.to_string();
            count = content.matches(search).count();
            if count > 0 {
                let new_content = content.replace(search, replacement);
                // Record as a full-buffer replace operation
                buf.history.push(crate::editor::history::EditOperation {
                    kind: crate::editor::history::EditKind::ReplaceAll {
                        old: content,
                        new: new_content.clone(),
                    },
                    line: 0,
                    col: 0,
                });
                buf.content = ropey::Rope::from_str(&new_content);
                buf.modified = true;
                buf.parse_tree();
            }
        }
        self.refresh_search_matches();
        count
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

fn clamp_dimension(value: u16, min: u16, max: u16) -> u16 {
    let min = min.min(max);
    value.clamp(min, max.max(min))
}

fn text_line_count(text: &str) -> usize {
    text.lines().count().max(1)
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

    // ── next_tab / prev_tab ────────────────────────────────

    #[test]
    fn test_next_tab_cycles() {
        let mut app = make_app(&["A.java", "B.java", "C.java"]);
        assert_eq!(app.editor.active_buffer, 0);
        app.next_tab();
        assert_eq!(app.editor.active_buffer, 1);
        app.next_tab();
        assert_eq!(app.editor.active_buffer, 2);
        app.next_tab();
        assert_eq!(app.editor.active_buffer, 0); // wraps
    }

    #[test]
    fn test_prev_tab_cycles() {
        let mut app = make_app(&["A.java", "B.java", "C.java"]);
        assert_eq!(app.editor.active_buffer, 0);
        app.prev_tab();
        assert_eq!(app.editor.active_buffer, 2); // wraps
        app.prev_tab();
        assert_eq!(app.editor.active_buffer, 1);
    }

    #[test]
    fn test_next_tab_single_buffer_noop() {
        let mut app = make_app(&["A.java"]);
        app.next_tab();
        assert_eq!(app.editor.active_buffer, 0);
    }

    // ── Undo/Redo ──────────────────────────────────────────

    fn make_app_with_text(text: &str) -> App {
        let mut app = App::new();
        let mut buf = Buffer::new();
        buf.content = ropey::Rope::from_str(text);
        buf.path = Some(PathBuf::from("test.txt"));
        app.editor.buffers.push(buf);
        app
    }

    #[test]
    fn test_undo_insert_char() {
        let mut app = make_app_with_text("ab");
        app.editor.cursor.line = 0;
        app.editor.cursor.col = 2;
        if let Some(buf) = app.current_buffer_mut() {
            buf.insert_char(0, 2, 'c');
        }
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "abc");
        app.undo();
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "ab");
        assert_eq!(app.editor.cursor.col, 2);
    }

    #[test]
    fn test_undo_delete_char() {
        let mut app = make_app_with_text("abc");
        if let Some(buf) = app.current_buffer_mut() {
            buf.delete_char(0, 2); // delete 'c'
        }
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "ab");
        app.undo();
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "abc");
        assert_eq!(app.editor.cursor.col, 2);
    }

    #[test]
    fn test_undo_insert_str() {
        let mut app = make_app_with_text("ac");
        if let Some(buf) = app.current_buffer_mut() {
            buf.insert_str(0, 1, "bb");
        }
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "abbc");
        app.undo();
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "ac");
    }

    #[test]
    fn test_undo_insert_newline() {
        let mut app = make_app_with_text("ab");
        if let Some(buf) = app.current_buffer_mut() {
            buf.insert_newline(0, 1);
        }
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "a\nb");
        app.undo();
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "ab");
    }

    #[test]
    fn test_undo_delete_newline() {
        let mut app = make_app_with_text("a\nb");
        if let Some(buf) = app.current_buffer_mut() {
            buf.delete_char(0, 1); // delete '\n'
        }
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "ab");
        app.undo();
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "a\nb");
    }

    #[test]
    fn test_redo_insert_char() {
        let mut app = make_app_with_text("ab");
        if let Some(buf) = app.current_buffer_mut() {
            buf.insert_char(0, 2, 'c');
        }
        app.undo();
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "ab");
        app.redo();
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "abc");
        assert_eq!(app.editor.cursor.col, 3);
    }

    #[test]
    fn test_redo_delete_char() {
        let mut app = make_app_with_text("abc");
        if let Some(buf) = app.current_buffer_mut() {
            buf.delete_char(0, 2);
        }
        app.undo();
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "abc");
        app.redo();
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "ab");
    }

    #[test]
    fn test_redo_insert_newline() {
        let mut app = make_app_with_text("ab");
        if let Some(buf) = app.current_buffer_mut() {
            buf.insert_newline(0, 1);
        }
        app.undo();
        app.redo();
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "a\nb");
        assert_eq!(app.editor.cursor.line, 1);
        assert_eq!(app.editor.cursor.col, 0);
    }

    #[test]
    fn test_undo_empty_history_is_noop() {
        let mut app = make_app_with_text("ab");
        app.undo(); // should not panic
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "ab");
    }

    #[test]
    fn test_redo_empty_is_noop() {
        let mut app = make_app_with_text("ab");
        app.redo(); // should not panic
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "ab");
    }

    #[test]
    fn test_undo_redo_replace_all() {
        let mut app = make_app_with_text("hello world hello");
        app.replace_all("hello", "hi");
        assert_eq!(
            app.current_buffer().unwrap().content.to_string(),
            "hi world hi"
        );
        app.undo();
        assert_eq!(
            app.current_buffer().unwrap().content.to_string(),
            "hello world hello"
        );
        app.redo();
        assert_eq!(
            app.current_buffer().unwrap().content.to_string(),
            "hi world hi"
        );
    }

    #[test]
    fn test_new_edit_clears_redo() {
        let mut app = make_app_with_text("ab");
        if let Some(buf) = app.current_buffer_mut() {
            buf.insert_char(0, 2, 'c');
        }
        app.undo();
        // Now insert something new — redo should be gone
        if let Some(buf) = app.current_buffer_mut() {
            buf.insert_char(0, 2, 'd');
        }
        app.redo(); // should be noop
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "abd");
    }

    // ── Clipboard ──────────────────────────────────────────

    #[test]
    fn test_copy_line() {
        let mut app = make_app_with_text("hello\nworld\n");
        app.editor.cursor.line = 0;
        app.copy_line();
        assert_eq!(app.editor.clipboard, "hello\n");
    }

    #[test]
    fn test_cut_line() {
        let mut app = make_app_with_text("hello\nworld\n");
        app.editor.cursor.line = 0;
        app.cut_line();
        assert_eq!(app.editor.clipboard, "hello\n");
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "world\n");
    }

    #[test]
    fn test_paste_single_line() {
        let mut app = make_app_with_text("ab");
        app.editor.clipboard = "XY".to_string();
        app.editor.cursor.line = 0;
        app.editor.cursor.col = 1;
        app.paste();
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "aXYb");
        assert_eq!(app.editor.cursor.col, 3);
    }

    #[test]
    fn test_paste_empty_clipboard_noop() {
        let mut app = make_app_with_text("ab");
        app.editor.clipboard = String::new();
        app.paste();
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "ab");
    }

    #[test]
    fn test_cut_paste_cycle() {
        let mut app = make_app_with_text("first\nsecond\nthird\n");
        app.editor.cursor.line = 1;
        app.cut_line();
        assert_eq!(app.editor.clipboard, "second\n");
        // Now paste at beginning
        app.editor.cursor.line = 0;
        app.editor.cursor.col = 0;
        app.paste();
        assert!(app
            .current_buffer()
            .unwrap()
            .content
            .to_string()
            .starts_with("second\n"));
    }

    // ── Search ─────────────────────────────────────────────

    #[test]
    fn test_set_search_query() {
        let mut app = make_app_with_text("hello world hello");
        app.set_search_query("hello".to_string());
        assert!(app.editor.search_active);
        assert_eq!(app.editor.search_matches.len(), 2);
    }

    #[test]
    fn test_set_search_empty_clears() {
        let mut app = make_app_with_text("hello");
        app.set_search_query("hello".to_string());
        assert!(app.editor.search_active);
        app.set_search_query("".to_string());
        assert!(!app.editor.search_active);
        assert!(app.editor.search_matches.is_empty());
    }

    #[test]
    fn test_search_case_insensitive() {
        let mut app = make_app_with_text("Hello hELLO hello");
        app.set_search_query("hello".to_string());
        assert_eq!(app.editor.search_matches.len(), 3);
    }

    #[test]
    fn test_clear_search() {
        let mut app = make_app_with_text("hello");
        app.set_search_query("hello".to_string());
        app.clear_search();
        assert!(!app.editor.search_active);
        assert!(app.editor.search_matches.is_empty());
        assert!(app.editor.selected_search_match.is_none());
    }

    #[test]
    fn test_jump_to_search_match_forward() {
        let mut app = make_app_with_text("aaa\naaa\naaa");
        app.set_search_query("aaa".to_string());
        assert!(app.editor.selected_search_match.is_some());
        let first = app.editor.selected_search_match.unwrap();
        app.jump_to_search_match(true);
        let second = app.editor.selected_search_match.unwrap();
        assert_ne!(first, second);
    }

    // ── Replace ────────────────────────────────────────────

    #[test]
    fn test_replace_all_basic() {
        let mut app = make_app_with_text("foo bar foo");
        let count = app.replace_all("foo", "baz");
        assert_eq!(count, 2);
        assert_eq!(
            app.current_buffer().unwrap().content.to_string(),
            "baz bar baz"
        );
    }

    #[test]
    fn test_replace_all_empty_search() {
        let mut app = make_app_with_text("hello");
        let count = app.replace_all("", "world");
        assert_eq!(count, 0);
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "hello");
    }

    #[test]
    fn test_replace_all_no_match() {
        let mut app = make_app_with_text("hello");
        let count = app.replace_all("xyz", "abc");
        assert_eq!(count, 0);
    }

    #[test]
    fn test_replace_current_match() {
        let mut app = make_app_with_text("foo bar foo");
        app.set_search_query("foo".to_string());
        let result = app.replace_current_match("baz");
        assert!(result);
        let content = app.current_buffer().unwrap().content.to_string();
        // One foo should be replaced
        assert!(content.contains("baz"));
    }

    #[test]
    fn test_replace_current_match_no_selection() {
        let mut app = make_app_with_text("hello");
        let result = app.replace_current_match("world");
        assert!(!result);
    }

    // ── current_buffer ─────────────────────────────────────

    #[test]
    fn test_current_buffer_empty() {
        let app = App::new();
        assert!(app.current_buffer().is_none());
    }

    #[test]
    fn test_current_buffer_mut_empty() {
        let mut app = App::new();
        assert!(app.current_buffer_mut().is_none());
    }

    // ── screen / layout helpers ────────────────────────────

    #[test]
    fn test_set_screen_size() {
        let mut app = App::new();
        app.set_screen_size(80, 24);
        assert_eq!(app.ui.screen_width, 80);
        assert_eq!(app.ui.screen_height, 24);
    }

    #[test]
    fn test_panel_height_hidden() {
        let mut app = App::new();
        app.ui.panel_visible = false;
        assert_eq!(app.panel_height(), 0);
    }

    #[test]
    fn test_panel_height_visible() {
        let mut app = App::new();
        app.ui.panel_visible = true;
        assert!(app.panel_height() > 0);
    }

    #[test]
    fn test_sidebar_width_uses_runtime_state() {
        let mut app = App::new();
        app.set_sidebar_width(30);
        assert_eq!(app.sidebar_width(), 30);
    }

    #[test]
    fn test_right_panel_width_uses_runtime_state() {
        let mut app = App::new();
        app.ui.right_panel_visible = true;
        app.set_right_panel_width(32);
        assert_eq!(app.right_panel_width(), 32);
    }

    #[test]
    fn test_panel_height_clamps_to_available_space() {
        let mut app = App::new();
        app.ui.panel_visible = true;
        app.set_screen_size(80, 20);
        app.set_panel_height(40);
        assert_eq!(app.panel_height(), 12);
    }

    // ── undo on empty buffer ───────────────────────────────

    #[test]
    fn test_undo_no_buffers() {
        let mut app = App::new();
        app.undo(); // should not panic
    }

    #[test]
    fn test_redo_no_buffers() {
        let mut app = App::new();
        app.redo(); // should not panic
    }

    // ── Replace-range undo/redo ────────────────────────────

    #[test]
    fn test_replace_current_match_undo_restores_original() {
        let mut app = make_app_with_text("foo bar foo");
        app.set_search_query("foo".to_string());
        let original = app.current_buffer().unwrap().content.to_string();
        app.replace_current_match("baz");
        app.undo();
        assert_eq!(
            app.current_buffer().unwrap().content.to_string(),
            original,
            "undo after replace_current_match should restore full original buffer"
        );
    }

    #[test]
    fn test_replace_current_match_redo_reapplies() {
        let mut app = make_app_with_text("foo bar foo");
        app.set_search_query("foo".to_string());
        app.replace_current_match("baz");
        let after = app.current_buffer().unwrap().content.to_string();
        app.undo();
        app.redo();
        assert_eq!(
            app.current_buffer().unwrap().content.to_string(),
            after,
            "redo after undo of replace_current_match should re-apply the same range"
        );
    }

    #[test]
    fn test_replace_current_match_longer_replacement_undo() {
        let mut app = make_app_with_text("aa bb cc");
        app.set_search_query("bb".to_string());
        let original = app.current_buffer().unwrap().content.to_string();
        app.replace_current_match("longer");
        assert!(app
            .current_buffer()
            .unwrap()
            .content
            .to_string()
            .contains("longer"));
        app.undo();
        assert_eq!(app.current_buffer().unwrap().content.to_string(), original);
    }

    #[test]
    fn test_replace_current_match_shorter_replacement_undo() {
        let mut app = make_app_with_text("aa longerword cc");
        app.set_search_query("longerword".to_string());
        let original = app.current_buffer().unwrap().content.to_string();
        app.replace_current_match("x");
        assert!(app
            .current_buffer()
            .unwrap()
            .content
            .to_string()
            .contains("x"));
        app.undo();
        assert_eq!(app.current_buffer().unwrap().content.to_string(), original);
    }

    #[test]
    fn test_replace_current_match_repeated_cycle() {
        let mut app = make_app_with_text("cat dog cat dog");
        app.set_search_query("cat".to_string());
        let original = app.current_buffer().unwrap().content.to_string();
        // Replace first match
        app.replace_current_match("fox");
        // Replace second match
        app.replace_current_match("fox");
        // Verify both replaced
        let content = app.current_buffer().unwrap().content.to_string();
        assert!(
            !content.contains("cat"),
            "both cats should be replaced: {content}"
        );
        // Undo twice
        app.undo();
        app.undo();
        assert_eq!(
            app.current_buffer().unwrap().content.to_string(),
            original,
            "two undos should restore original"
        );
    }
}
