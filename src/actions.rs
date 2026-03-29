use std::path::PathBuf;

use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};

use crate::app::{App, EditorMode, FocusedPanel, PanelTab};
use crate::event::{AppEvent, EventSender, JobKind, JobResult};
use crate::project::detector::BuildSystem;
use crate::ui::command_pal::PaletteMode;
use crate::ui::popup::Popup;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    SaveCurrent,
    CloseCurrentTab,
    ToggleSidebar,
    ToggleBottomPanel,
    OpenProjectPrompt,
    FocusSidebar,
    OpenCommandPaletteCommands,
    OpenCommandPaletteFiles,
    OpenCommandPaletteClasses,
    OpenCommandPaletteMembers,
    ShowSearch,
    ShowGotoLine,
    BuildProject,
    RunProject,
    RunProjectWithMain {
        main_class: String,
    },
    TestProject,
    OpenLazyGit,
    OpenLocation {
        path: PathBuf,
        line: usize,
        col: usize,
    },
    Undo,
    Redo,
    CopyLine,
    CutLine,
    Paste,
    ShowReplace,
    ToggleBreakpoint,
    ToggleGoalsPanel,
    DebugStart,
    DebugStop,
    #[allow(dead_code)]
    DebugContinue,
    DebugStepOver,
    DebugStepInto,
    Quit,
    ShowMessage {
        title: &'static str,
        message: &'static str,
    },
    ShowKeymapReference,
    ShowRecentProjects,
}

#[derive(Debug, Clone)]
pub struct CommandDescriptor {
    pub label: &'static str,
    pub description: &'static str,
    pub action: Action,
}

pub const COMMANDS: &[CommandDescriptor] = &[
    CommandDescriptor {
        label: "Save File",
        description: "Ctrl+S",
        action: Action::SaveCurrent,
    },
    CommandDescriptor {
        label: "Close Tab",
        description: "Ctrl+W",
        action: Action::CloseCurrentTab,
    },
    CommandDescriptor {
        label: "Toggle Sidebar",
        description: "Alt+1",
        action: Action::ToggleSidebar,
    },
    CommandDescriptor {
        label: "Toggle Bottom Panel",
        description: "Alt+4",
        action: Action::ToggleBottomPanel,
    },
    CommandDescriptor {
        label: "Build Project",
        description: "F9",
        action: Action::BuildProject,
    },
    CommandDescriptor {
        label: "Run Project",
        description: "Shift+F10",
        action: Action::RunProject,
    },
    CommandDescriptor {
        label: "Test Project",
        description: "",
        action: Action::TestProject,
    },
    CommandDescriptor {
        label: "Find in File",
        description: "Ctrl+F",
        action: Action::ShowSearch,
    },
    CommandDescriptor {
        label: "Go to File",
        description: "Ctrl+Shift+N",
        action: Action::OpenCommandPaletteFiles,
    },
    CommandDescriptor {
        label: "Go to Class",
        description: "Ctrl+Shift+O",
        action: Action::OpenCommandPaletteClasses,
    },
    CommandDescriptor {
        label: "Go to Member",
        description: "Ctrl+Shift+M",
        action: Action::OpenCommandPaletteMembers,
    },
    CommandDescriptor {
        label: "Go to Line",
        description: "Ctrl+G",
        action: Action::ShowGotoLine,
    },
    CommandDescriptor {
        label: "Open Project",
        description: "",
        action: Action::OpenProjectPrompt,
    },
    CommandDescriptor {
        label: "Command Palette",
        description: "Ctrl+Shift+P",
        action: Action::OpenCommandPaletteCommands,
    },
    CommandDescriptor {
        label: "Open LazyGit",
        description: "Ctrl+Shift+G",
        action: Action::OpenLazyGit,
    },
    CommandDescriptor {
        label: "Undo",
        description: "Ctrl+Z",
        action: Action::Undo,
    },
    CommandDescriptor {
        label: "Redo",
        description: "Ctrl+Y",
        action: Action::Redo,
    },
    CommandDescriptor {
        label: "Copy Line",
        description: "Ctrl+C",
        action: Action::CopyLine,
    },
    CommandDescriptor {
        label: "Cut Line",
        description: "Ctrl+X",
        action: Action::CutLine,
    },
    CommandDescriptor {
        label: "Paste",
        description: "Ctrl+V",
        action: Action::Paste,
    },
    CommandDescriptor {
        label: "Replace...",
        description: "Ctrl+H",
        action: Action::ShowReplace,
    },
    CommandDescriptor {
        label: "Toggle Breakpoint",
        description: "Ctrl+F8",
        action: Action::ToggleBreakpoint,
    },
    CommandDescriptor {
        label: "Quit",
        description: "Ctrl+Q",
        action: Action::Quit,
    },
];

pub fn dispatch(app: &mut App, action: Action, events: &EventSender) {
    match action {
        Action::SaveCurrent => {
            let _ = app.save_current();
        }
        Action::CloseCurrentTab => app.close_current_tab(),
        Action::ToggleSidebar => app.ui.sidebar_visible = !app.ui.sidebar_visible,
        Action::ToggleBottomPanel => {
            app.ui.panel_visible = !app.ui.panel_visible;
            if app.ui.panel_visible {
                app.ui.focused_panel = FocusedPanel::BottomPanel;
                if app.ui.panel_tab == PanelTab::Terminal {
                    let _ = app.ensure_terminal(events);
                }
            } else if app.ui.focused_panel == FocusedPanel::BottomPanel {
                app.ui.focused_panel = FocusedPanel::Editor;
            }
        }
        Action::OpenProjectPrompt => {
            app.ui.popup = Some(Popup::OpenPath {
                input: String::new(),
            });
        }
        Action::FocusSidebar => app.ui.focused_panel = FocusedPanel::Sidebar,
        Action::OpenCommandPaletteCommands => {
            app.ui.command_palette = Some(crate::ui::command_pal::CommandPalette::new(
                PaletteMode::Command,
            ));
            app.editor.mode = EditorMode::CommandPalette;
            crate::ui::command_pal::refresh_for_app(app);
        }
        Action::OpenCommandPaletteFiles => {
            app.ui.command_palette = Some(crate::ui::command_pal::CommandPalette::new(
                PaletteMode::File,
            ));
            app.editor.mode = EditorMode::CommandPalette;
            crate::ui::command_pal::refresh_for_app(app);
        }
        Action::OpenCommandPaletteClasses => {
            app.ui.command_palette = Some(crate::ui::command_pal::CommandPalette::new(
                PaletteMode::Class,
            ));
            app.editor.mode = EditorMode::CommandPalette;
            crate::ui::command_pal::refresh_for_app(app);
        }
        Action::OpenCommandPaletteMembers => {
            app.ui.command_palette = Some(crate::ui::command_pal::CommandPalette::new(
                PaletteMode::Member,
            ));
            app.editor.mode = EditorMode::CommandPalette;
            crate::ui::command_pal::refresh_for_app(app);
        }
        Action::ShowSearch => {
            app.ui.popup = Some(Popup::Search {
                input: String::new(),
            });
        }
        Action::ShowGotoLine => {
            app.ui.popup = Some(Popup::GotoLine {
                input: String::new(),
            });
        }
        Action::BuildProject => start_job(app, events, JobKind::Build),
        Action::RunProject => start_run(app, events),
        Action::RunProjectWithMain { main_class } => {
            start_run_with_main(app, events, main_class.clone())
        }
        Action::TestProject => start_job(app, events, JobKind::Test),
        Action::Undo => app.undo(),
        Action::Redo => app.redo(),
        Action::CopyLine => app.copy_line(),
        Action::CutLine => app.cut_line(),
        Action::Paste => app.paste(),
        Action::ShowReplace => {
            app.ui.popup = Some(Popup::Replace {
                search: String::new(),
                replace: String::new(),
                active_field: 0,
            });
        }
        Action::ToggleBreakpoint => {
            let line = app.editor.cursor.line;
            let idx = app.editor.active_buffer;
            if let Some(buf) = app.editor.buffers.get_mut(idx) {
                if buf.breakpoints.contains(&line) {
                    buf.breakpoints.remove(&line);
                } else {
                    buf.breakpoints.insert(line);
                }
            }
        }
        Action::ToggleGoalsPanel => {
            app.ui.right_panel_visible = !app.ui.right_panel_visible;
        }
        Action::DebugStart => {
            // Validate adapter availability
            let adapter_cmd = match &app.config.debug.adapter_cmd {
                Some(cmd) => cmd.clone(),
                None => {
                    app.ui.popup = Some(Popup::Message {
                        title: "Debug".to_string(),
                        message: "No debug adapter configured.\nSet JJED_JAVA_DAP_CMD to the adapter command (e.g., java-debug-adapter).".to_string(),
                    });
                    return;
                }
            };

            // Discover main class
            let main_class = match app.workspace.project.as_ref() {
                Some(project) => {
                    let mains = crate::project::java_run::discover_main_classes(&project.root_dir);
                    match mains.len() {
                        0 => {
                            app.ui.popup = Some(Popup::Message {
                                title: "Debug".to_string(),
                                message: "No runnable main class found in src/main/java."
                                    .to_string(),
                            });
                            return;
                        }
                        1 => mains[0].fqn.clone(),
                        _ => {
                            // Multiple mains: use the first or let user choose
                            mains[0].fqn.clone()
                        }
                    }
                }
                None => {
                    app.ui.popup = Some(Popup::Message {
                        title: "Debug".to_string(),
                        message: "No project open.".to_string(),
                    });
                    return;
                }
            };

            // Collect breakpoints from open buffers
            let mut breakpoint_files: Vec<(String, Vec<usize>)> = Vec::new();
            for buf in &app.editor.buffers {
                if let Some(path) = &buf.path {
                    let lines: Vec<usize> = buf.breakpoints.iter().copied().collect();
                    if !lines.is_empty() {
                        breakpoint_files.push((path.to_string_lossy().into_owned(), lines));
                    }
                }
            }

            let project_dir = app
                .workspace
                .project
                .as_ref()
                .map(|p| p.root_dir.clone())
                .unwrap_or_else(|| std::path::PathBuf::from("."));
            let adapter_args = app.config.debug.adapter_args.clone();

            app.debug.active = true;
            app.debug.status = crate::debug::state::DebugStatus::Starting;
            app.debug.selected_main_class = Some(main_class.clone());
            app.debug.output = format!("Debug session starting...\nMain class: {}\n", main_class);
            app.ui.panel_visible = true;
            app.ui.panel_tab = PanelTab::Debug;

            let events = events.clone();
            let result = crate::debug::worker::start_debug_worker(
                &adapter_cmd,
                &adapter_args,
                &main_class,
                &project_dir,
                &breakpoint_files,
                events,
            );

            match result {
                Ok(cmd_tx) => {
                    app.debug.worker_tx = Some(cmd_tx);
                    app.debug.output.push_str("Debug adapter started.\n");
                }
                Err(err) => {
                    app.debug.status = crate::debug::state::DebugStatus::Idle;
                    app.debug.active = false;
                    app.debug.last_error = Some(err.clone());
                    app.debug
                        .output
                        .push_str(&format!("Debug start failed: {}\n", err));
                }
            }
        }
        Action::DebugStop => {
            app.debug.reset();
        }
        Action::DebugContinue => {
            if let (Some(tx), Some(thread_id)) = (&app.debug.worker_tx, app.debug.active_thread_id)
            {
                let _ = tx.send(crate::debug::state::DebugWorkerCommand::Continue(thread_id));
                app.debug.status = crate::debug::state::DebugStatus::Running;
                app.debug.current_line = None;
            }
        }
        Action::DebugStepOver => {
            if let (Some(tx), Some(thread_id)) = (&app.debug.worker_tx, app.debug.active_thread_id)
            {
                let _ = tx.send(crate::debug::state::DebugWorkerCommand::StepOver(thread_id));
                app.debug.status = crate::debug::state::DebugStatus::Running;
                app.debug.current_line = None;
            }
        }
        Action::DebugStepInto => {
            if let (Some(tx), Some(thread_id)) = (&app.debug.worker_tx, app.debug.active_thread_id)
            {
                let _ = tx.send(crate::debug::state::DebugWorkerCommand::StepInto(thread_id));
                app.debug.status = crate::debug::state::DebugStatus::Running;
                app.debug.current_line = None;
            }
        }
        Action::OpenLazyGit => open_lazygit(app),
        Action::OpenLocation { path, line, col } => app.open_file_at(path, line, col),
        Action::Quit => app.ui.running = false,
        Action::ShowMessage { title, message } => {
            app.ui.popup = Some(Popup::Message {
                title: title.to_string(),
                message: message.to_string(),
            });
        }
        Action::ShowKeymapReference => {
            app.ui.popup = Some(Popup::KeymapReference { scroll: 0 });
        }
        Action::ShowRecentProjects => {
            if app.recent_projects.is_empty() {
                app.ui.popup = Some(Popup::Message {
                    title: "Open Recent".to_string(),
                    message: "No recent projects.".to_string(),
                });
            } else {
                let paths: Vec<String> = app
                    .recent_projects
                    .iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect();
                app.ui.popup = Some(Popup::RecentProjects {
                    paths,
                    selected: 0,
                    scroll: 0,
                });
            }
        }
    }
}

fn start_job(app: &mut App, events: &EventSender, kind: JobKind) {
    let Some(project) = app.workspace.project.clone() else {
        app.jobs.build_output =
            "No project detected. Open a Maven or Gradle project directory.".to_string();
        app.ui.panel_visible = true;
        app.ui.panel_tab = PanelTab::Build;
        return;
    };

    if project.build_system == BuildSystem::None {
        app.jobs.build_output =
            "No build system detected. Open a project with a supported build system.".to_string();
        app.ui.panel_visible = true;
        app.ui.panel_tab = PanelTab::Build;
        return;
    }

    app.ui.panel_visible = true;
    app.ui.panel_tab = PanelTab::Build;
    app.jobs.active = Some(kind);

    let dir = project.root_dir.clone();
    let build_system = project.build_system;

    let mut cmd = match (build_system, kind) {
        (BuildSystem::Maven, JobKind::Build) => crate::project::maven::build_cmd(&dir),
        (BuildSystem::Maven, JobKind::Run) => crate::project::maven::run_cmd(&dir),
        (BuildSystem::Maven, JobKind::Test) => crate::project::maven::test_cmd(&dir),
        (BuildSystem::Gradle, JobKind::Build) => crate::project::gradle::build_cmd(&dir),
        (BuildSystem::Gradle, JobKind::Run) => crate::project::gradle::run_cmd(&dir),
        (BuildSystem::Gradle, JobKind::Test) => crate::project::gradle::test_cmd(&dir),
        (BuildSystem::Cargo, JobKind::Build) => crate::project::cargo_build::build_cmd(&dir),
        (BuildSystem::Cargo, JobKind::Run) => crate::project::cargo_build::run_cmd(&dir),
        (BuildSystem::Cargo, JobKind::Test) => crate::project::cargo_build::test_cmd(&dir),
        (BuildSystem::Npm, JobKind::Build) => crate::project::npm::build_cmd(&dir),
        (BuildSystem::Npm, JobKind::Run) => crate::project::npm::run_cmd(&dir),
        (BuildSystem::Npm, JobKind::Test) => crate::project::npm::test_cmd(&dir),
        (BuildSystem::Make, JobKind::Build) => crate::project::make::build_cmd(&dir),
        (BuildSystem::Make, JobKind::Run) => crate::project::make::run_cmd(&dir),
        (BuildSystem::Make, JobKind::Test) => crate::project::make::test_cmd(&dir),
        (BuildSystem::None, _) => unreachable!(),
    };

    let label = match kind {
        JobKind::Build => "Running build",
        JobKind::Run => "Running application",
        JobKind::Test => "Running tests",
    };
    app.jobs.build_output = format!("{label}: {:?}\n\n", cmd);
    app.jobs.problems.clear();

    let sender = events.clone();
    std::thread::spawn(move || {
        let result = match cmd.output() {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                let text = format!("{}\n{}", stdout, stderr);
                let diagnostics = if matches!(kind, JobKind::Build | JobKind::Test) {
                    match build_system {
                        BuildSystem::Maven => crate::project::maven::parse_errors(&text),
                        BuildSystem::Gradle => crate::project::gradle::parse_errors(&text),
                        BuildSystem::Cargo => crate::project::cargo_build::parse_errors(&text),
                        BuildSystem::Npm => crate::project::npm::parse_errors(&text),
                        BuildSystem::Make => crate::project::make::parse_errors(&text),
                        BuildSystem::None => Vec::new(),
                    }
                } else {
                    Vec::new()
                };

                JobResult {
                    kind,
                    output: text,
                    diagnostics,
                    success: output.status.success(),
                }
            }
            Err(err) => JobResult {
                kind,
                output: format!("Command failed: {err}"),
                diagnostics: Vec::new(),
                success: false,
            },
        };

        let _ = sender.send(AppEvent::JobFinished(result));
    });
}

/// Determine the right run command for Java projects:
/// - Spring Boot: use `mvn spring-boot:run` / `gradle bootRun`
/// - Plain Java with exactly one main class: use `mvn exec:java` / gradle init-script
/// - Plain Java with multiple mains: open the command palette in RunTarget mode
/// - No mains found: show popup
fn start_run(app: &mut App, events: &EventSender) {
    let Some(project) = app.workspace.project.as_ref() else {
        app.jobs.build_output =
            "No project detected. Open a Maven or Gradle project directory.".to_string();
        app.ui.panel_visible = true;
        app.ui.panel_tab = PanelTab::Build;
        return;
    };

    if project.build_system == BuildSystem::None {
        app.jobs.build_output =
            "No build system detected. Open a project with a supported build system.".to_string();
        app.ui.panel_visible = true;
        app.ui.panel_tab = PanelTab::Build;
        return;
    }

    let dir = project.root_dir.clone();

    // For Maven/Gradle, check if Spring Boot or plain Java
    match project.build_system {
        BuildSystem::Maven | BuildSystem::Gradle => {
            if project.is_spring_boot {
                // Spring Boot: use the existing run_cmd (spring-boot:run / bootRun)
                start_job(app, events, JobKind::Run);
            } else {
                // Plain Java: discover main classes
                let mains = crate::project::java_run::discover_main_classes(&dir);
                match mains.len() {
                    0 => {
                        app.ui.popup = Some(Popup::Message {
                            title: "Run".to_string(),
                            message: "No runnable main class found in src/main/java.\nAdd a class with `public static void main(String[] args)`.".to_string(),
                        });
                    }
                    1 => {
                        // Single main class: run directly
                        let main_class = mains[0].fqn.clone();
                        start_run_with_main(app, events, main_class);
                    }
                    _ => {
                        // Multiple main classes: open palette in RunTarget mode
                        app.ui.command_palette = Some(crate::ui::command_pal::CommandPalette::new(
                            crate::ui::command_pal::PaletteMode::RunTarget,
                        ));
                        app.editor.mode = EditorMode::CommandPalette;
                        crate::ui::command_pal::refresh_for_app(app);
                    }
                }
            }
        }
        _ => {
            // Non-Java build systems: just use normal run
            start_job(app, events, JobKind::Run);
        }
    }
}

fn start_run_with_main(app: &mut App, events: &EventSender, main_class: String) {
    let Some(project) = app.workspace.project.as_ref() else {
        app.jobs.build_output = "No project detected.".to_string();
        app.ui.panel_visible = true;
        app.ui.panel_tab = PanelTab::Build;
        return;
    };

    let dir = project.root_dir.clone();
    let build_system = project.build_system;

    app.ui.panel_visible = true;
    app.ui.panel_tab = PanelTab::Build;
    app.jobs.active = Some(JobKind::Run);

    let mut cmd = match build_system {
        BuildSystem::Maven => crate::project::maven::run_main_cmd(&dir, &main_class),
        BuildSystem::Gradle => crate::project::gradle::run_main_cmd(&dir, &main_class),
        _ => {
            app.jobs.build_output =
                "Plain Java run is only supported for Maven and Gradle.".to_string();
            app.jobs.active = None;
            return;
        }
    };

    app.jobs.build_output = format!("Running main class: {}\n{:?}\n\n", main_class, cmd);
    app.jobs.problems.clear();

    let sender = events.clone();
    std::thread::spawn(move || {
        let result = match cmd.output() {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                let text = format!("{}\n{}", stdout, stderr);
                JobResult {
                    kind: JobKind::Run,
                    output: text,
                    diagnostics: Vec::new(),
                    success: output.status.success(),
                }
            }
            Err(err) => JobResult {
                kind: JobKind::Run,
                output: format!("Command failed: {err}"),
                diagnostics: Vec::new(),
                success: false,
            },
        };
        let _ = sender.send(AppEvent::JobFinished(result));
    });
}

#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod tests {
    use super::*;

    fn make_test_app() -> App {
        let mut app = App::new();
        let mut buf = crate::editor::buffer::Buffer::new();
        buf.content = ropey::Rope::from_str("hello\nworld\n");
        buf.path = Some(PathBuf::from("test.txt"));
        app.editor.buffers.push(buf);
        app
    }

    fn make_sender() -> EventSender {
        EventSender::test_sender()
    }

    #[test]
    fn test_commands_not_empty() {
        assert!(!COMMANDS.is_empty());
        assert!(COMMANDS.len() >= 20);
    }

    #[test]
    fn test_commands_have_labels() {
        for cmd in COMMANDS {
            assert!(!cmd.label.is_empty());
        }
    }

    #[test]
    fn test_dispatch_toggle_sidebar() {
        let mut app = make_test_app();
        let sender = make_sender();
        let was_visible = app.ui.sidebar_visible;
        dispatch(&mut app, Action::ToggleSidebar, &sender);
        assert_ne!(app.ui.sidebar_visible, was_visible);
    }

    #[test]
    fn test_dispatch_toggle_bottom_panel() {
        let mut app = make_test_app();
        let sender = make_sender();
        let was_visible = app.ui.panel_visible;
        dispatch(&mut app, Action::ToggleBottomPanel, &sender);
        assert_ne!(app.ui.panel_visible, was_visible);
    }

    #[test]
    fn test_dispatch_undo() {
        let mut app = make_test_app();
        let sender = make_sender();
        // Insert a char then undo
        if let Some(buf) = app.current_buffer_mut() {
            buf.insert_char(0, 0, 'X');
        }
        dispatch(&mut app, Action::Undo, &sender);
        assert_eq!(
            app.current_buffer().unwrap().content.to_string(),
            "hello\nworld\n"
        );
    }

    #[test]
    fn test_dispatch_redo() {
        let mut app = make_test_app();
        let sender = make_sender();
        if let Some(buf) = app.current_buffer_mut() {
            buf.insert_char(0, 0, 'X');
        }
        dispatch(&mut app, Action::Undo, &sender);
        dispatch(&mut app, Action::Redo, &sender);
        assert_eq!(
            app.current_buffer().unwrap().content.to_string(),
            "Xhello\nworld\n"
        );
    }

    #[test]
    fn test_dispatch_copy_line() {
        let mut app = make_test_app();
        let sender = make_sender();
        dispatch(&mut app, Action::CopyLine, &sender);
        assert_eq!(app.editor.clipboard, "hello\n");
    }

    #[test]
    fn test_dispatch_cut_line() {
        let mut app = make_test_app();
        let sender = make_sender();
        dispatch(&mut app, Action::CutLine, &sender);
        assert_eq!(app.editor.clipboard, "hello\n");
        assert_eq!(app.current_buffer().unwrap().content.to_string(), "world\n");
    }

    #[test]
    fn test_dispatch_paste() {
        let mut app = make_test_app();
        let sender = make_sender();
        app.editor.clipboard = "XY".to_string();
        app.editor.cursor.col = 0;
        dispatch(&mut app, Action::Paste, &sender);
        assert!(app
            .current_buffer()
            .unwrap()
            .content
            .to_string()
            .starts_with("XY"));
    }

    #[test]
    fn test_dispatch_show_search() {
        let mut app = make_test_app();
        let sender = make_sender();
        dispatch(&mut app, Action::ShowSearch, &sender);
        assert!(matches!(app.ui.popup, Some(Popup::Search { .. })));
    }

    #[test]
    fn test_dispatch_show_goto_line() {
        let mut app = make_test_app();
        let sender = make_sender();
        dispatch(&mut app, Action::ShowGotoLine, &sender);
        assert!(matches!(app.ui.popup, Some(Popup::GotoLine { .. })));
    }

    #[test]
    fn test_dispatch_show_replace() {
        let mut app = make_test_app();
        let sender = make_sender();
        dispatch(&mut app, Action::ShowReplace, &sender);
        assert!(matches!(app.ui.popup, Some(Popup::Replace { .. })));
    }

    #[test]
    fn test_dispatch_toggle_breakpoint() {
        let mut app = make_test_app();
        let sender = make_sender();
        app.editor.cursor.line = 0;
        dispatch(&mut app, Action::ToggleBreakpoint, &sender);
        assert!(app.current_buffer().unwrap().breakpoints.contains(&0));
        dispatch(&mut app, Action::ToggleBreakpoint, &sender);
        assert!(!app.current_buffer().unwrap().breakpoints.contains(&0));
    }

    #[test]
    fn test_dispatch_toggle_goals_panel() {
        let mut app = make_test_app();
        let sender = make_sender();
        let was = app.ui.right_panel_visible;
        dispatch(&mut app, Action::ToggleGoalsPanel, &sender);
        assert_ne!(app.ui.right_panel_visible, was);
    }

    #[test]
    fn test_dispatch_debug_start_no_adapter() {
        let mut app = make_test_app();
        let sender = make_sender();
        // No adapter configured -> popup, no active session
        assert!(app.config.debug.adapter_cmd.is_none());
        dispatch(&mut app, Action::DebugStart, &sender);
        assert!(!app.debug.active);
        assert!(matches!(app.ui.popup, Some(Popup::Message { .. })));
    }

    #[test]
    fn test_dispatch_debug_start_no_project() {
        let mut app = make_test_app();
        let sender = make_sender();
        app.config.debug.adapter_cmd = Some("/nonexistent/adapter".to_string());
        // No project open -> popup
        assert!(app.workspace.project.is_none());
        dispatch(&mut app, Action::DebugStart, &sender);
        assert!(!app.debug.active);
        assert!(matches!(app.ui.popup, Some(Popup::Message { .. })));
    }

    #[test]
    fn test_dispatch_debug_stop() {
        let mut app = make_test_app();
        let sender = make_sender();
        app.debug.active = true;
        dispatch(&mut app, Action::DebugStop, &sender);
        assert!(!app.debug.active);
    }

    #[test]
    fn test_dispatch_debug_continue_no_session() {
        let mut app = make_test_app();
        let sender = make_sender();
        app.debug.active = true;
        // No worker_tx -> no-op, status unchanged
        assert!(app.debug.worker_tx.is_none());
        dispatch(&mut app, Action::DebugContinue, &sender);
        assert_eq!(app.debug.status, crate::debug::state::DebugStatus::Idle);
    }

    #[test]
    fn test_dispatch_debug_step_over_no_session() {
        let mut app = make_test_app();
        let sender = make_sender();
        app.debug.active = true;
        // No worker_tx -> no-op
        dispatch(&mut app, Action::DebugStepOver, &sender);
        assert!(!app.debug.output.contains("Step over"));
    }

    #[test]
    fn test_dispatch_debug_step_into_no_session() {
        let mut app = make_test_app();
        let sender = make_sender();
        app.debug.active = true;
        // No worker_tx -> no-op
        dispatch(&mut app, Action::DebugStepInto, &sender);
        assert!(!app.debug.output.contains("Step into"));
    }

    #[test]
    fn test_dispatch_quit() {
        let mut app = make_test_app();
        let sender = make_sender();
        dispatch(&mut app, Action::Quit, &sender);
        assert!(!app.ui.running);
    }

    #[test]
    fn test_dispatch_show_message() {
        let mut app = make_test_app();
        let sender = make_sender();
        dispatch(
            &mut app,
            Action::ShowMessage {
                title: "Test",
                message: "Hello",
            },
            &sender,
        );
        assert!(matches!(app.ui.popup, Some(Popup::Message { .. })));
    }

    #[test]
    fn test_dispatch_show_keymap_reference() {
        let mut app = make_test_app();
        let sender = make_sender();
        dispatch(&mut app, Action::ShowKeymapReference, &sender);
        assert!(matches!(app.ui.popup, Some(Popup::KeymapReference { .. })));
    }

    #[test]
    fn test_dispatch_show_recent_projects_empty() {
        let mut app = make_test_app();
        let sender = make_sender();
        app.recent_projects.clear();
        dispatch(&mut app, Action::ShowRecentProjects, &sender);
        assert!(matches!(app.ui.popup, Some(Popup::Message { .. })));
    }

    #[test]
    fn test_dispatch_open_command_palette() {
        let mut app = make_test_app();
        let sender = make_sender();
        dispatch(&mut app, Action::OpenCommandPaletteCommands, &sender);
        assert!(app.ui.command_palette.is_some());
        assert_eq!(app.editor.mode, EditorMode::CommandPalette);
    }

    #[test]
    fn test_dispatch_close_tab() {
        let mut app = make_test_app();
        let sender = make_sender();
        dispatch(&mut app, Action::CloseCurrentTab, &sender);
        assert!(app.editor.buffers.is_empty());
    }

    #[test]
    fn test_start_job_no_project() {
        let mut app = make_test_app();
        let sender = make_sender();
        dispatch(&mut app, Action::BuildProject, &sender);
        assert!(app.jobs.build_output.contains("No project detected"));
    }
}

fn open_lazygit(app: &mut App) {
    let current_dir = app
        .workspace
        .project
        .as_ref()
        .map(|project| project.root_dir.clone())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));

    let mut stdout = std::io::stdout();
    let _ = disable_raw_mode();
    let _ = execute!(stdout, LeaveAlternateScreen, DisableMouseCapture);

    let status = std::process::Command::new("lazygit")
        .current_dir(&current_dir)
        .status();

    let _ = enable_raw_mode();
    let _ = execute!(stdout, EnterAlternateScreen, EnableMouseCapture);

    match status {
        Ok(exit) if exit.success() => {}
        Ok(exit) => {
            app.ui.popup = Some(Popup::Message {
                title: "LazyGit".to_string(),
                message: format!("lazygit exited with status {exit}."),
            });
        }
        Err(err) => {
            app.ui.popup = Some(Popup::Message {
                title: "LazyGit".to_string(),
                message: format!("Failed to launch lazygit: {err}"),
            });
        }
    }
}
