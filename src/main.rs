mod actions;
mod app;
mod config;
mod debug;
mod editor;
mod event;
mod input;
mod navigation;
mod project;
mod recent;
mod terminal;
mod ui;

use std::io;

use clap::Parser;
use crossterm::{
    cursor::Show,
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::app::App;

struct TerminalCleanupGuard {
    active: bool,
}

impl TerminalCleanupGuard {
    fn new() -> Self {
        Self { active: true }
    }

    fn disarm(&mut self) {
        self.active = false;
    }
}

impl Drop for TerminalCleanupGuard {
    fn drop(&mut self) {
        if !self.active {
            return;
        }

        let _ = disable_raw_mode();
        let mut stdout = io::stdout();
        let _ = execute!(stdout, LeaveAlternateScreen, DisableMouseCapture, Show);
    }
}

#[derive(Parser, Debug)]
#[command(name = "jjed", about = "Console IDE for Java")]
struct Args {
    /// Path to file or project directory to open
    path: Option<String>,

    /// Disable sidebar on startup
    #[arg(long)]
    no_sidebar: bool,
}

fn main() -> Result<(), io::Error> {
    let args = Args::parse();

    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let mut cleanup_guard = TerminalCleanupGuard::new();
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Create app
    let mut app = App::new();

    // Open path (default to current directory)
    if let Some(path) = args.path.as_deref() {
        let p = std::path::PathBuf::from(path);
        if p.is_dir() {
            app.set_project_dir(p);
        } else if p.is_file() {
            let parent = p.parent().map(|d| d.to_path_buf());
            app.open_file(p);
            if let Some(dir) = parent {
                app.set_project_dir(dir);
            }
        }
    } else if let Some(last) = app.recent_projects.first().cloned() {
        app.set_project_dir(last);
    }

    if args.no_sidebar {
        app.ui.sidebar_visible = false;
    }

    // Start event loop
    let (event_tx, events) = event::spawn_event_poller();

    // Main loop
    loop {
        // Render
        terminal.draw(|f| {
            ui::draw(f, &mut app);
        })?;

        // Handle events
        match events.recv() {
            Ok(event) => {
                input::keybindings::handle_event(&mut app, &event, &event_tx);
            }
            Err(_) => {
                // Channel closed, exit
                break;
            }
        }

        if !app.ui.running {
            break;
        }
    }

    app.terminal.shutdown();

    // Restore terminal
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture,
        Show
    )?;
    cleanup_guard.disarm();

    Ok(())
}
