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
            shell: default_shell(),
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
    let modifier_param = terminal_modifier_param(mods);

    let mut bytes = if ctrl {
        match code {
            KeyCode::Char(ch) if ch.is_ascii_alphabetic() => {
                vec![(ch.to_ascii_lowercase() as u8)
                    .saturating_sub(b'a')
                    .saturating_add(1)]
            }
            KeyCode::Char(' ') => vec![0],
            KeyCode::Enter => vec![b'\n'],
            KeyCode::Left => encode_csi_with_modifier('D', modifier_param),
            KeyCode::Right => encode_csi_with_modifier('C', modifier_param),
            KeyCode::Up => encode_csi_with_modifier('A', modifier_param),
            KeyCode::Down => encode_csi_with_modifier('B', modifier_param),
            KeyCode::Home => encode_csi_with_modifier('H', modifier_param),
            KeyCode::End => encode_csi_with_modifier('F', modifier_param),
            KeyCode::Delete => encode_tilde_sequence(3, modifier_param),
            KeyCode::Insert => encode_tilde_sequence(2, modifier_param),
            KeyCode::PageUp => encode_tilde_sequence(5, modifier_param),
            KeyCode::PageDown => encode_tilde_sequence(6, modifier_param),
            KeyCode::Tab => encode_csi_with_modifier('Z', modifier_param),
            _ => return None,
        }
    } else {
        match code {
            KeyCode::Char(ch) => ch.to_string().into_bytes(),
            KeyCode::Enter => vec![b'\r'],
            KeyCode::Tab => vec![b'\t'],
            KeyCode::BackTab => b"\x1b[Z".to_vec(),
            KeyCode::Backspace => vec![0x7f],
            KeyCode::Esc => vec![0x1b],
            KeyCode::Left => encode_arrow_like('D', modifier_param),
            KeyCode::Right => encode_arrow_like('C', modifier_param),
            KeyCode::Up => encode_arrow_like('A', modifier_param),
            KeyCode::Down => encode_arrow_like('B', modifier_param),
            KeyCode::Home => encode_home_end('H', modifier_param),
            KeyCode::End => encode_home_end('F', modifier_param),
            KeyCode::Delete => encode_tilde_sequence(3, modifier_param),
            KeyCode::Insert => encode_tilde_sequence(2, modifier_param),
            KeyCode::PageUp => encode_tilde_sequence(5, modifier_param),
            KeyCode::PageDown => encode_tilde_sequence(6, modifier_param),
            KeyCode::F(num) => encode_function_key(num, modifier_param)?,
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

fn terminal_modifier_param(mods: KeyModifiers) -> Option<u8> {
    let mut param = 1;
    if mods.contains(KeyModifiers::SHIFT) {
        param += 1;
    }
    if mods.contains(KeyModifiers::ALT) {
        param += 2;
    }
    if mods.contains(KeyModifiers::CONTROL) {
        param += 4;
    }

    (param > 1).then_some(param)
}

fn encode_csi_with_modifier(final_char: char, modifier_param: Option<u8>) -> Vec<u8> {
    match modifier_param {
        Some(param) => format!("\x1b[1;{}{}", param, final_char).into_bytes(),
        None => format!("\x1b[{}", final_char).into_bytes(),
    }
}

fn encode_arrow_like(final_char: char, modifier_param: Option<u8>) -> Vec<u8> {
    encode_csi_with_modifier(final_char, modifier_param)
}

fn encode_home_end(final_char: char, modifier_param: Option<u8>) -> Vec<u8> {
    match modifier_param {
        Some(param) => format!("\x1b[1;{}{}", param, final_char).into_bytes(),
        None => format!("\x1b[{}", final_char).into_bytes(),
    }
}

fn encode_tilde_sequence(code: u8, modifier_param: Option<u8>) -> Vec<u8> {
    match modifier_param {
        Some(param) => format!("\x1b[{};{}~", code, param).into_bytes(),
        None => format!("\x1b[{}~", code).into_bytes(),
    }
}

fn encode_function_key(num: u8, modifier_param: Option<u8>) -> Option<Vec<u8>> {
    match num {
        1 => Some(encode_ss3_or_modified('P', modifier_param)),
        2 => Some(encode_ss3_or_modified('Q', modifier_param)),
        3 => Some(encode_ss3_or_modified('R', modifier_param)),
        4 => Some(encode_ss3_or_modified('S', modifier_param)),
        5 => Some(encode_tilde_sequence(15, modifier_param)),
        6 => Some(encode_tilde_sequence(17, modifier_param)),
        7 => Some(encode_tilde_sequence(18, modifier_param)),
        8 => Some(encode_tilde_sequence(19, modifier_param)),
        9 => Some(encode_tilde_sequence(20, modifier_param)),
        10 => Some(encode_tilde_sequence(21, modifier_param)),
        11 => Some(encode_tilde_sequence(23, modifier_param)),
        12 => Some(encode_tilde_sequence(24, modifier_param)),
        _ => None,
    }
}

fn encode_ss3_or_modified(final_char: char, modifier_param: Option<u8>) -> Vec<u8> {
    match modifier_param {
        Some(param) => format!("\x1b[1;{}{}", param, final_char).into_bytes(),
        None => format!("\x1bO{}", final_char).into_bytes(),
    }
}

fn default_shell() -> String {
    #[cfg(windows)]
    {
        preferred_windows_shell(std::env::var("COMSPEC").ok().as_deref())
    }

    #[cfg(not(windows))]
    {
        preferred_unix_shell(std::env::var("SHELL").ok().as_deref())
    }
}

fn preferred_unix_shell(shell_env: Option<&str>) -> String {
    if let Some(shell) = shell_env.filter(|shell| !shell.trim().is_empty()) {
        return shell.to_string();
    }

    let candidates = ["/bin/zsh", "/bin/bash", "/bin/sh"];
    first_existing_path(&candidates)
        .unwrap_or("/bin/sh")
        .to_string()
}

#[cfg(any(windows, test))]
fn preferred_windows_shell(comspec_env: Option<&str>) -> String {
    comspec_env
        .filter(|shell| !shell.trim().is_empty())
        .unwrap_or("powershell.exe")
        .to_string()
}

fn first_existing_path<'a>(candidates: &'a [&'a str]) -> Option<&'a str> {
    candidates
        .iter()
        .copied()
        .find(|candidate| Path::new(candidate).exists())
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
    #[cfg(not(windows))]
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
        assert_eq!(
            encode_key(KeyModifiers::NONE, KeyCode::Char('a')),
            Some(vec![b'a'])
        );
    }

    #[test]
    fn test_encode_ctrl_c() {
        assert_eq!(
            encode_key(KeyModifiers::CONTROL, KeyCode::Char('c')),
            Some(vec![3])
        );
    }

    #[test]
    fn test_encode_left_arrow() {
        assert_eq!(
            encode_key(KeyModifiers::NONE, KeyCode::Left),
            Some(b"\x1b[D".to_vec())
        );
    }

    #[test]
    fn test_encode_ctrl_left_arrow() {
        assert_eq!(
            encode_key(KeyModifiers::CONTROL, KeyCode::Left),
            Some(b"\x1b[1;5D".to_vec())
        );
    }

    #[test]
    fn test_encode_backtab() {
        assert_eq!(
            encode_key(KeyModifiers::SHIFT, KeyCode::BackTab),
            Some(b"\x1b[Z".to_vec())
        );
    }

    #[test]
    fn test_encode_alt_utf8_char() {
        assert_eq!(
            encode_key(KeyModifiers::ALT, KeyCode::Char('é')),
            Some("\u{1b}é".as_bytes().to_vec())
        );
    }

    #[test]
    fn test_encode_f11() {
        assert_eq!(
            encode_key(KeyModifiers::NONE, KeyCode::F(11)),
            Some(b"\x1b[23~".to_vec())
        );
    }

    #[test]
    fn test_encode_unsupported_key_returns_none() {
        assert_eq!(encode_key(KeyModifiers::NONE, KeyCode::Null), None);
    }

    #[test]
    fn test_apply_output_updates_screen() {
        let mut state = TerminalState::new(20, 4);
        state.apply_output(b"hello");
        assert!(state.screen_text().contains("hello"));
    }

    #[test]
    fn test_preferred_unix_shell_prefers_env() {
        assert_eq!(
            preferred_unix_shell(Some("/tmp/custom-shell")),
            "/tmp/custom-shell"
        );
    }

    #[test]
    fn test_preferred_unix_shell_uses_known_fallback() {
        let shell = preferred_unix_shell(None);
        assert!(["/bin/zsh", "/bin/bash", "/bin/sh"].contains(&shell.as_str()));
    }

    #[test]
    fn test_preferred_windows_shell_prefers_comspec() {
        assert_eq!(
            preferred_windows_shell(Some("C:\\Windows\\System32\\cmd.exe")),
            "C:\\Windows\\System32\\cmd.exe"
        );
    }

    #[test]
    fn test_preferred_windows_shell_falls_back_to_powershell() {
        assert_eq!(preferred_windows_shell(None), "powershell.exe");
    }
}
