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
    DebugMessage(crate::debug::protocol::DapMessage),
    TerminalOutput(Vec<u8>),
    TerminalExit(String),
    InputError(String),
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
            let poll_ok = match event::poll(Duration::from_millis(50)) {
                Ok(true) => true,
                Ok(false) => continue,
                Err(e) => {
                    let _ = tx.send(AppEvent::InputError(format!("Event poll failed: {}", e)));
                    break;
                }
            };
            if poll_ok {
                match event::read() {
                    Ok(CrosstermEvent::Key(key)) => {
                        if tx.send(AppEvent::Key(key)).is_err() {
                            break;
                        }
                    }
                    Ok(CrosstermEvent::Mouse(mouse)) => {
                        if tx.send(AppEvent::Mouse(mouse)).is_err() {
                            break;
                        }
                    }
                    Ok(CrosstermEvent::Resize(w, h)) => {
                        if tx.send(AppEvent::Resize(w, h)).is_err() {
                            break;
                        }
                    }
                    Ok(_) => {}
                    Err(e) => {
                        let _ = tx.send(AppEvent::InputError(format!("Event read failed: {}", e)));
                        break;
                    }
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

    /// Create a sender for testing (receiver is dropped immediately)
    #[cfg(test)]
    pub fn test_sender() -> Self {
        let (tx, _rx) = mpsc::channel();
        Self { tx }
    }
}
