use std::sync::mpsc;
use std::time::Duration;

use crossterm::event::{self, Event as CrosstermEvent, KeyEvent, MouseEvent};

use crate::editor::buffer::Diagnostic;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    Build,
    Run,
    Test,
}

#[derive(Debug)]
pub struct JobResult {
    pub kind: JobKind,
    pub output: String,
    pub diagnostics: Vec<Diagnostic>,
    pub success: bool,
}

pub enum AppEvent {
    Key(KeyEvent),
    Mouse(MouseEvent),
    Resize(u16, u16),
    JobFinished(JobResult),
}

pub struct EventReceiver {
    rx: mpsc::Receiver<AppEvent>,
}

#[derive(Clone)]
pub struct EventSender {
    tx: mpsc::Sender<AppEvent>,
}

pub fn spawn_event_poller() -> (EventSender, EventReceiver) {
    let (tx, rx) = mpsc::channel();
    let sender = EventSender { tx: tx.clone() };

    std::thread::spawn(move || {
        loop {
            if event::poll(Duration::from_millis(50)).unwrap_or(false) {
                match event::read().unwrap() {
                    CrosstermEvent::Key(key) => {
                        if tx.send(AppEvent::Key(key)).is_err() {
                            break;
                        }
                    }
                    CrosstermEvent::Mouse(mouse) => {
                        if tx.send(AppEvent::Mouse(mouse)).is_err() {
                            break;
                        }
                    }
                    CrosstermEvent::Resize(w, h) => {
                        if tx.send(AppEvent::Resize(w, h)).is_err() {
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
    });

    (sender, EventReceiver { rx })
}

impl EventReceiver {
    pub fn recv(&self) -> Result<AppEvent, mpsc::RecvError> {
        self.rx.recv()
    }

    #[allow(dead_code)]
    pub fn try_recv(&self) -> Result<AppEvent, mpsc::TryRecvError> {
        self.rx.try_recv()
    }
}

impl EventSender {
    pub fn send(&self, event: AppEvent) -> Result<(), mpsc::SendError<AppEvent>> {
        self.tx.send(event)
    }
}
