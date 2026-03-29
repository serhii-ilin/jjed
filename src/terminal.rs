use std::io::{Read, Write};
use std::path::Path;
use std::sync::mpsc;

use crossterm::event::{KeyCode, KeyModifiers};
use portable_pty::{CommandBuilder, PtySize};

use crate::event::{AppEvent, EventSender};

#[derive(Debug)]
pub enum TerminalCommand {
    Input(Vec<u8>),
    Resize { cols: u16, rows: u16 },
    Shutdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalStatus {
    Idle,
    Starting,
    Running,
    Exited,
    Error,
}

pub struct TerminalState {
    pub parser: vt100::Parser,
    pub writer_tx: Option<mpsc::Sender<TerminalCommand>>,
    pub status: TerminalStatus,
    pub shell: String,
    pub last_error: Option<String>,
}

impl Default for TerminalState {
    fn default() -> Self {
        Self::new(120, 8)
    }
}

impl TerminalState {
    pub fn new(cols: u16, rows: u16) -> Self {
        let rows = rows.max(1);
        let cols = cols.max(1);
        Self {
            parser: vt100::Parser::new(rows, cols, 1000),
            writer_tx: None,
            status: TerminalStatus::Idle,
            shell: std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".to_string()),
            last_error: None,
        }
    }

    pub fn ensure_started(
        &mut self,
        cols: u16,
        rows: u16,
        workdir: Option<&Path>,
        events: &EventSender,
    ) -> Result<(), String> {
        self.resize(cols, rows);
        if self.writer_tx.is_some() {
            return Ok(());
        }

        self.status = TerminalStatus::Starting;
        match start_terminal_worker(
            &self.shell,
            cols.max(1),
            rows.max(1),
            workdir,
            events.clone(),
        ) {
            Ok(tx) => {
                self.writer_tx = Some(tx);
                self.status = TerminalStatus::Running;
                self.last_error = None;
                Ok(())
            }
            Err(err) => {
                self.status = TerminalStatus::Error;
                self.last_error = Some(err.clone());
                Err(err)
            }
        }
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        let cols = cols.max(1);
        let rows = rows.max(1);
        self.parser.set_size(rows, cols);
        if let Some(tx) = &self.writer_tx {
            let _ = tx.send(TerminalCommand::Resize { cols, rows });
        }
    }

    pub fn apply_output(&mut self, bytes: &[u8]) {
        self.parser.process(bytes);
        if self.status == TerminalStatus::Starting {
            self.status = TerminalStatus::Running;
        }
    }

    pub fn handle_exit(&mut self, message: String) {
        self.writer_tx = None;
        self.status = TerminalStatus::Exited;
        if !message.is_empty() {
            self.last_error = Some(message);
        }
    }

    pub fn send_input(&mut self, bytes: Vec<u8>) -> bool {
        if let Some(tx) = &self.writer_tx {
            tx.send(TerminalCommand::Input(bytes)).is_ok()
        } else {
            false
        }
    }

    pub fn shutdown(&mut self) {
        if let Some(tx) = self.writer_tx.take() {
            let _ = tx.send(TerminalCommand::Shutdown);
        }
    }

    pub fn screen_text(&self) -> String {
        self.parser.screen().contents().to_string()
    }
}

pub fn encode_key(mods: KeyModifiers, code: KeyCode) -> Option<Vec<u8>> {
    let ctrl = mods.contains(KeyModifiers::CONTROL);
    let alt = mods.contains(KeyModifiers::ALT);

    let mut bytes = if ctrl {
        match code {
            KeyCode::Char(ch) if ch.is_ascii_alphabetic() => {
                vec![(ch.to_ascii_lowercase() as u8).saturating_sub(b'a').saturating_add(1)]
            }
            KeyCode::Char(' ') => vec![0],
            KeyCode::Enter => vec![b'\n'],
            _ => return None,
        }
    } else {
        match code {
            KeyCode::Char(ch) => ch.to_string().into_bytes(),
            KeyCode::Enter => vec![b'\r'],
            KeyCode::Tab => vec![b'\t'],
            KeyCode::Backspace => vec![0x7f],
            KeyCode::Esc => vec![0x1b],
            KeyCode::Left => b"\x1b[D".to_vec(),
            KeyCode::Right => b"\x1b[C".to_vec(),
            KeyCode::Up => b"\x1b[A".to_vec(),
            KeyCode::Down => b"\x1b[B".to_vec(),
            KeyCode::Home => b"\x1b[H".to_vec(),
            KeyCode::End => b"\x1b[F".to_vec(),
            KeyCode::Delete => b"\x1b[3~".to_vec(),
            KeyCode::PageUp => b"\x1b[5~".to_vec(),
            KeyCode::PageDown => b"\x1b[6~".to_vec(),
            _ => return None,
        }
    };

    if alt && matches!(code, KeyCode::Char(_)) {
        let mut prefixed = vec![0x1b];
        prefixed.extend(bytes);
        bytes = prefixed;
    }

    Some(bytes)
}

fn start_terminal_worker(
    shell: &str,
    cols: u16,
    rows: u16,
    workdir: Option<&Path>,
    events: EventSender,
) -> Result<mpsc::Sender<TerminalCommand>, String> {
    let pty_system = portable_pty::native_pty_system();
    let pair = pty_system
        .openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| format!("Failed to open PTY: {}", e))?;

    let mut cmd = CommandBuilder::new(shell);
    cmd.env("TERM", "xterm-256color");
    cmd.cwd(
        workdir
            .map(|path| path.to_path_buf())
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| ".".into())),
    );

    let mut child = pair
        .slave
        .spawn_command(cmd)
        .map_err(|e| format!("Failed to spawn shell: {}", e))?;
    drop(pair.slave);

    let mut reader = pair
        .master
        .try_clone_reader()
        .map_err(|e| format!("Failed to open PTY reader: {}", e))?;
    let mut writer = pair
        .master
        .take_writer()
        .map_err(|e| format!("Failed to open PTY writer: {}", e))?;
    let master = pair.master;

    let (cmd_tx, cmd_rx) = mpsc::channel::<TerminalCommand>();

    let events_reader = events.clone();
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => {
                    let _ = events_reader.send(AppEvent::TerminalExit(
                        "Terminal session ended.".to_string(),
                    ));
                    break;
                }
                Ok(n) => {
                    let _ = events_reader.send(AppEvent::TerminalOutput(buf[..n].to_vec()));
                }
                Err(err) => {
                    let _ = events_reader.send(AppEvent::TerminalExit(format!(
                        "Terminal read failed: {}",
                        err
                    )));
                    break;
                }
            }
        }
    });

    std::thread::spawn(move || {
        while let Ok(cmd) = cmd_rx.recv() {
            match cmd {
                TerminalCommand::Input(bytes) => {
                    if writer.write_all(&bytes).is_err() || writer.flush().is_err() {
                        break;
                    }
                }
                TerminalCommand::Resize { cols, rows } => {
                    let _ = master.resize(PtySize {
                        rows,
                        cols,
                        pixel_width: 0,
                        pixel_height: 0,
                    });
                }
                TerminalCommand::Shutdown => {
                    let _ = child.kill();
                    break;
                }
            }
        }
        let _ = child.wait();
    });

    Ok(cmd_tx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encode_char_key() {
        assert_eq!(encode_key(KeyModifiers::NONE, KeyCode::Char('a')), Some(vec![b'a']));
    }

    #[test]
    fn test_encode_ctrl_c() {
        assert_eq!(encode_key(KeyModifiers::CONTROL, KeyCode::Char('c')), Some(vec![3]));
    }

    #[test]
    fn test_encode_left_arrow() {
        assert_eq!(
            encode_key(KeyModifiers::NONE, KeyCode::Left),
            Some(b"\x1b[D".to_vec())
        );
    }

    #[test]
    fn test_apply_output_updates_screen() {
        let mut state = TerminalState::new(20, 4);
        state.apply_output(b"hello");
        assert!(state.screen_text().contains("hello"));
    }
}
