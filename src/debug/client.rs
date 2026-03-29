use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicI64, Ordering};

use serde_json::{json, Value};

use super::protocol::{self, DapMessage};
use super::state::{DebugStatus, StackFrame, Variable};
use crate::event::{AppEvent, EventSender};

static SEQ: AtomicI64 = AtomicI64::new(1);

fn next_seq() -> i64 {
    SEQ.fetch_add(1, Ordering::SeqCst)
}

pub struct DebugClient {
    child: Child,
}

impl DebugClient {
    /// Spawn a debug adapter process (e.g., java debug adapter)
    pub fn spawn(adapter_cmd: &str, adapter_args: &[&str]) -> Result<Self, String> {
        let child = Command::new(adapter_cmd)
            .args(adapter_args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to start debug adapter: {}", e))?;

        Ok(Self { child })
    }

    pub fn send_request(&mut self, command: &str, arguments: Option<Value>) -> Result<(), String> {
        let msg = DapMessage::request(next_seq(), command, arguments);
        let encoded = protocol::encode(&msg);
        if let Some(stdin) = self.child.stdin.as_mut() {
            stdin
                .write_all(encoded.as_bytes())
                .map_err(|e| format!("Write failed: {}", e))?;
            stdin.flush().map_err(|e| format!("Flush failed: {}", e))?;
        }
        Ok(())
    }

    pub fn initialize(&mut self) -> Result<(), String> {
        self.send_request(
            "initialize",
            Some(json!({
                "clientID": "jjed",
                "clientName": "jjed",
                "adapterID": "java",
                "pathFormat": "path",
                "linesStartAt1": true,
                "columnsStartAt1": true,
                "supportsVariableType": true,
            })),
        )
    }

    pub fn launch(&mut self, main_class: &str, project_dir: &str) -> Result<(), String> {
        self.send_request(
            "launch",
            Some(json!({
                "mainClass": main_class,
                "projectName": "",
                "cwd": project_dir,
                "console": "internalConsole",
            })),
        )
    }

    pub fn set_breakpoints(
        &mut self,
        file: &str,
        lines: &[usize],
    ) -> Result<(), String> {
        let breakpoints: Vec<Value> = lines
            .iter()
            .map(|l| json!({ "line": l + 1 })) // DAP uses 1-based lines
            .collect();
        self.send_request(
            "setBreakpoints",
            Some(json!({
                "source": { "path": file },
                "breakpoints": breakpoints,
            })),
        )
    }

    pub fn continue_execution(&mut self, thread_id: i64) -> Result<(), String> {
        self.send_request("continue", Some(json!({ "threadId": thread_id })))
    }

    pub fn step_over(&mut self, thread_id: i64) -> Result<(), String> {
        self.send_request("next", Some(json!({ "threadId": thread_id })))
    }

    pub fn step_into(&mut self, thread_id: i64) -> Result<(), String> {
        self.send_request("stepIn", Some(json!({ "threadId": thread_id })))
    }

    pub fn stack_trace(&mut self, thread_id: i64) -> Result<(), String> {
        self.send_request("stackTrace", Some(json!({ "threadId": thread_id })))
    }

    pub fn scopes(&mut self, frame_id: i64) -> Result<(), String> {
        self.send_request("scopes", Some(json!({ "frameId": frame_id })))
    }

    pub fn variables(&mut self, variables_reference: i64) -> Result<(), String> {
        self.send_request(
            "variables",
            Some(json!({ "variablesReference": variables_reference })),
        )
    }

    pub fn disconnect(&mut self) -> Result<(), String> {
        let _ = self.send_request("disconnect", Some(json!({ "terminateDebuggee": true })));
        let _ = self.child.kill();
        Ok(())
    }

    /// Take stdout from the child process for reading DAP responses.
    /// The client retains stdin for sending requests.
    pub fn take_reader(&mut self) -> Option<std::process::ChildStdout> {
        self.child.stdout.take()
    }

    /// Start a background thread that reads DAP responses and sends events
    pub fn start_reader_thread(mut self, events: EventSender) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {
            let stdout = match self.child.stdout.take() {
                Some(s) => s,
                None => return,
            };
            let mut reader = std::io::BufReader::new(stdout);
            let mut buffer = Vec::new();
            let mut temp = [0u8; 4096];

            loop {
                match reader.read(&mut temp) {
                    Ok(0) => break,
                    Ok(n) => {
                        buffer.extend_from_slice(&temp[..n]);
                        // Try to decode messages
                        while let Some((msg, consumed)) = protocol::decode(&buffer) {
                            buffer.drain(..consumed);
                            let _ = events.send(AppEvent::DebugMessage(msg));
                        }
                    }
                    Err(_) => break,
                }
            }
        })
    }
}

/// Parse stack frames from DAP response body
pub fn parse_stack_frames(body: &Value) -> Vec<StackFrame> {
    let mut frames = Vec::new();
    if let Some(stack_frames) = body.get("stackFrames").and_then(|v| v.as_array()) {
        for frame in stack_frames {
            let id = frame.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
            let name = frame
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let file = frame
                .get("source")
                .and_then(|s| s.get("path"))
                .and_then(|v| v.as_str())
                .map(PathBuf::from);
            let line = frame
                .get("line")
                .and_then(|v| v.as_u64())
                .unwrap_or(1) as usize;
            frames.push(StackFrame {
                id,
                name,
                file,
                line: line.saturating_sub(1), // Convert to 0-based
            });
        }
    }
    frames
}

/// Parse variables from DAP response body
pub fn parse_variables(body: &Value) -> Vec<Variable> {
    let mut vars = Vec::new();
    if let Some(variables) = body.get("variables").and_then(|v| v.as_array()) {
        for var in variables {
            let name = var
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let value = var
                .get("value")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let var_type = var
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            vars.push(Variable {
                name,
                value,
                var_type,
            });
        }
    }
    vars
}

/// Parse the first available variables reference from a scopes response body.
pub fn parse_scope_variables_reference(body: &Value) -> Option<i64> {
    body.get("scopes")
        .and_then(|v| v.as_array())
        .and_then(|scopes| scopes.iter().find_map(|scope| {
            scope
                .get("variablesReference")
                .and_then(|v| v.as_i64())
                .filter(|reference| *reference > 0)
        }))
}

/// Parse status from a stopped event
pub fn parse_stopped_event(body: &Value) -> (DebugStatus, Option<i64>) {
    let thread_id = body.get("threadId").and_then(|v| v.as_i64());
    (DebugStatus::Stopped, thread_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_parse_stack_frames_basic() {
        let body = json!({
            "stackFrames": [
                {
                    "id": 1,
                    "name": "main",
                    "source": {"path": "/src/Main.java"},
                    "line": 10
                },
                {
                    "id": 2,
                    "name": "helper",
                    "source": {"path": "/src/Helper.java"},
                    "line": 25
                }
            ]
        });
        let frames = parse_stack_frames(&body);
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].name, "main");
        assert_eq!(frames[0].file, Some(PathBuf::from("/src/Main.java")));
        assert_eq!(frames[0].line, 9); // 1-based → 0-based
        assert_eq!(frames[1].name, "helper");
        assert_eq!(frames[1].line, 24);
    }

    #[test]
    fn test_parse_stack_frames_missing_source() {
        let body = json!({
            "stackFrames": [
                {
                    "id": 1,
                    "name": "native",
                    "line": 1
                }
            ]
        });
        let frames = parse_stack_frames(&body);
        assert_eq!(frames.len(), 1);
        assert!(frames[0].file.is_none());
        assert_eq!(frames[0].line, 0); // line 1 → 0-based
    }

    #[test]
    fn test_parse_stack_frames_empty() {
        let body = json!({});
        let frames = parse_stack_frames(&body);
        assert!(frames.is_empty());
    }

    #[test]
    fn test_parse_stack_frames_empty_array() {
        let body = json!({"stackFrames": []});
        let frames = parse_stack_frames(&body);
        assert!(frames.is_empty());
    }

    #[test]
    fn test_parse_stack_frames_missing_fields() {
        let body = json!({
            "stackFrames": [
                {} // all fields missing
            ]
        });
        let frames = parse_stack_frames(&body);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].id, 0);
        assert_eq!(frames[0].name, "");
        assert!(frames[0].file.is_none());
        assert_eq!(frames[0].line, 0);
    }

    #[test]
    fn test_parse_variables_basic() {
        let body = json!({
            "variables": [
                {"name": "x", "value": "42", "type": "int"},
                {"name": "msg", "value": "hello", "type": "String"}
            ]
        });
        let vars = parse_variables(&body);
        assert_eq!(vars.len(), 2);
        assert_eq!(vars[0].name, "x");
        assert_eq!(vars[0].value, "42");
        assert_eq!(vars[0].var_type, "int");
        assert_eq!(vars[1].name, "msg");
        assert_eq!(vars[1].value, "hello");
    }

    #[test]
    fn test_parse_variables_empty() {
        let body = json!({});
        let vars = parse_variables(&body);
        assert!(vars.is_empty());
    }

    #[test]
    fn test_parse_variables_missing_fields() {
        let body = json!({
            "variables": [
                {"name": "x"}
            ]
        });
        let vars = parse_variables(&body);
        assert_eq!(vars.len(), 1);
        assert_eq!(vars[0].name, "x");
        assert_eq!(vars[0].value, ""); // defaults to ""
        assert_eq!(vars[0].var_type, "");
    }

    #[test]
    fn test_parse_scope_variables_reference() {
        let body = json!({
            "scopes": [
                {"name": "Locals", "variablesReference": 42},
                {"name": "Globals", "variablesReference": 7}
            ]
        });
        assert_eq!(parse_scope_variables_reference(&body), Some(42));
    }

    #[test]
    fn test_parse_scope_variables_reference_missing() {
        let body = json!({"scopes": [{"name": "Locals", "variablesReference": 0}]});
        assert_eq!(parse_scope_variables_reference(&body), None);
    }

    #[test]
    fn test_parse_stopped_event_with_thread() {
        let body = json!({"threadId": 7, "reason": "breakpoint"});
        let (status, thread) = parse_stopped_event(&body);
        assert_eq!(status, DebugStatus::Stopped);
        assert_eq!(thread, Some(7));
    }

    #[test]
    fn test_parse_stopped_event_no_thread() {
        let body = json!({"reason": "step"});
        let (status, thread) = parse_stopped_event(&body);
        assert_eq!(status, DebugStatus::Stopped);
        assert!(thread.is_none());
    }
}
