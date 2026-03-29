use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct StackFrame {
    #[allow(dead_code)]
    pub id: i64,
    pub name: String,
    pub file: Option<PathBuf>,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct Variable {
    pub name: String,
    pub value: String,
    pub var_type: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebugStatus {
    Idle,
    Starting,
    Running,
    Stopped,
    Terminated,
}

pub struct DebugState {
    pub active: bool,
    pub status: DebugStatus,
    pub current_file: Option<PathBuf>,
    pub current_line: Option<usize>,
    pub stack_frames: Vec<StackFrame>,
    pub variables: Vec<Variable>,
    pub output: String,
    /// The active thread id during a stopped state.
    pub active_thread_id: Option<i64>,
    /// The main class selected for the current debug session.
    pub selected_main_class: Option<String>,
    /// Last error from the debug adapter, if any.
    pub last_error: Option<String>,
    /// Command sender to communicate with the debug worker thread.
    pub worker_tx: Option<std::sync::mpsc::Sender<DebugWorkerCommand>>,
}

impl Default for DebugState {
    fn default() -> Self {
        Self {
            active: false,
            status: DebugStatus::Idle,
            current_file: None,
            current_line: None,
            stack_frames: Vec::new(),
            variables: Vec::new(),
            output: String::new(),
            active_thread_id: None,
            selected_main_class: None,
            last_error: None,
            worker_tx: None,
        }
    }
}

impl DebugState {
    pub fn reset(&mut self) {
        self.active = false;
        self.status = DebugStatus::Idle;
        self.current_file = None;
        self.current_line = None;
        self.stack_frames.clear();
        self.variables.clear();
        self.output.clear();
        self.active_thread_id = None;
        self.selected_main_class = None;
        self.last_error = None;
        // Send disconnect to worker if still connected
        if let Some(tx) = self.worker_tx.take() {
            let _ = tx.send(DebugWorkerCommand::Disconnect);
        }
    }
}

/// Commands sent from the main thread to the debug worker.
#[allow(dead_code)]
#[derive(Debug)]
pub enum DebugWorkerCommand {
    Continue(i64),
    StepOver(i64),
    StepInto(i64),
    StackTrace(i64),
    Scopes(i64),
    Variables(i64),
    Disconnect,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_debug_state_default() {
        let state = DebugState::default();
        assert!(!state.active);
        assert_eq!(state.status, DebugStatus::Idle);
        assert!(state.current_file.is_none());
        assert!(state.current_line.is_none());
        assert!(state.stack_frames.is_empty());
        assert!(state.variables.is_empty());
        assert!(state.output.is_empty());
    }

    #[test]
    fn test_debug_state_reset() {
        let mut state = DebugState {
            active: true,
            status: DebugStatus::Running,
            current_file: Some(PathBuf::from("/test.java")),
            current_line: Some(42),
            ..DebugState::default()
        };
        state.stack_frames.push(StackFrame {
            id: 1,
            name: "main".to_string(),
            file: None,
            line: 0,
        });
        state.variables.push(Variable {
            name: "x".to_string(),
            value: "42".to_string(),
            var_type: "int".to_string(),
        });
        state.output = "Hello".to_string();

        state.reset();

        assert!(!state.active);
        assert_eq!(state.status, DebugStatus::Idle);
        assert!(state.current_file.is_none());
        assert!(state.current_line.is_none());
        assert!(state.stack_frames.is_empty());
        assert!(state.variables.is_empty());
        assert!(state.output.is_empty());
    }

    #[test]
    fn test_debug_status_eq() {
        assert_eq!(DebugStatus::Idle, DebugStatus::Idle);
        assert_ne!(DebugStatus::Running, DebugStatus::Stopped);
        assert_ne!(DebugStatus::Starting, DebugStatus::Terminated);
    }
}
