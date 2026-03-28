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
    TestProject,
    OpenLazyGit,
    OpenLocation {
        path: PathBuf,
        line: usize,
        col: usize,
    },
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
        Action::ToggleBottomPanel => app.ui.panel_visible = !app.ui.panel_visible,
        Action::OpenProjectPrompt => {
            app.ui.popup = Some(Popup::OpenPath {
                input: String::new(),
            });
        }
        Action::FocusSidebar => app.ui.focused_panel = FocusedPanel::Sidebar,
        Action::OpenCommandPaletteCommands => {
            app.ui.command_palette =
                Some(crate::ui::command_pal::CommandPalette::new(PaletteMode::Command));
            app.editor.mode = EditorMode::CommandPalette;
            crate::ui::command_pal::refresh_for_app(app);
        }
        Action::OpenCommandPaletteFiles => {
            app.ui.command_palette =
                Some(crate::ui::command_pal::CommandPalette::new(PaletteMode::File));
            app.editor.mode = EditorMode::CommandPalette;
            crate::ui::command_pal::refresh_for_app(app);
        }
        Action::OpenCommandPaletteClasses => {
            app.ui.command_palette =
                Some(crate::ui::command_pal::CommandPalette::new(PaletteMode::Class));
            app.editor.mode = EditorMode::CommandPalette;
            crate::ui::command_pal::refresh_for_app(app);
        }
        Action::OpenCommandPaletteMembers => {
            app.ui.command_palette =
                Some(crate::ui::command_pal::CommandPalette::new(PaletteMode::Member));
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
        Action::RunProject => start_job(app, events, JobKind::Run),
        Action::TestProject => start_job(app, events, JobKind::Test),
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
        let message = match kind {
            JobKind::Build => {
                "No build system detected. Open a Maven or Gradle project for build support."
            }
            JobKind::Run => {
                "No build system detected. Open a Maven or Gradle project for run support."
            }
            JobKind::Test => {
                "No build system detected. Open a Maven or Gradle project for test support."
            }
        };
        app.jobs.build_output = message.to_string();
        app.ui.panel_visible = true;
        app.ui.panel_tab = PanelTab::Build;
        return;
    }

    app.ui.panel_visible = true;
    app.ui.panel_tab = PanelTab::Build;
    app.jobs.active = Some(kind);

    let dir = project.root_dir.clone();
    let is_maven = project.build_system == BuildSystem::Maven;

    let mut cmd = match kind {
        JobKind::Build => {
            if is_maven {
                crate::project::maven::build_cmd(&dir)
            } else {
                crate::project::gradle::build_cmd(&dir)
            }
        }
        JobKind::Run => {
            if is_maven {
                crate::project::maven::run_cmd(&dir)
            } else {
                crate::project::gradle::run_cmd(&dir)
            }
        }
        JobKind::Test => {
            if is_maven {
                crate::project::maven::test_cmd(&dir)
            } else {
                crate::project::gradle::test_cmd(&dir)
            }
        }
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
                    if is_maven {
                        crate::project::maven::parse_errors(&text)
                    } else {
                        crate::project::gradle::parse_errors(&text)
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
