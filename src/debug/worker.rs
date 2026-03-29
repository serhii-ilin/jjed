use std::io::Read;
use std::path::Path;
use std::sync::mpsc;

use super::client::DebugClient;
use super::state::DebugWorkerCommand;
use crate::event::{AppEvent, EventSender};

/// Start a debug worker thread. Returns the command sender for the main thread
/// to control the session.
pub fn start_debug_worker(
    adapter_cmd: &str,
    adapter_args: &[String],
    main_class: &str,
    project_dir: &Path,
    breakpoint_files: &[(String, Vec<usize>)],
    events: EventSender,
) -> Result<mpsc::Sender<DebugWorkerCommand>, String> {
    let args: Vec<&str> = adapter_args.iter().map(|s| s.as_str()).collect();
    let mut client = DebugClient::spawn(adapter_cmd, &args)?;

    // Initialize the adapter
    client.initialize()?;

    // Set breakpoints
    for (file, lines) in breakpoint_files {
        if !lines.is_empty() {
            client.set_breakpoints(file, lines)?;
        }
    }

    // Launch the program
    client.launch(main_class, &project_dir.to_string_lossy())?;

    // Take stdout for the reader thread; client keeps stdin for sending requests
    let stdout = client
        .take_reader()
        .ok_or_else(|| "Debug adapter has no stdout".to_string())?;

    // Channel for the main thread to send commands to the worker
    let (cmd_tx, cmd_rx) = mpsc::channel::<DebugWorkerCommand>();

    // Start the DAP reader thread (reads responses/events from adapter stdout)
    let events_reader = events.clone();
    std::thread::spawn(move || {
        let mut reader = std::io::BufReader::new(stdout);
        let mut buffer = Vec::new();
        let mut temp = [0u8; 4096];

        loop {
            match reader.read(&mut temp) {
                Ok(0) => break,
                Ok(n) => {
                    buffer.extend_from_slice(&temp[..n]);
                    while let Some((msg, consumed)) = crate::debug::protocol::decode(&buffer) {
                        buffer.drain(..consumed);
                        let _ = events_reader.send(AppEvent::DebugMessage(msg));
                    }
                }
                Err(_) => break,
            }
        }
    });

    // Start the command worker thread (owns client for sending DAP requests)
    std::thread::spawn(move || {
        while let Ok(cmd) = cmd_rx.recv() {
            match cmd {
                DebugWorkerCommand::Continue(thread_id) => {
                    let _ = client.continue_execution(thread_id);
                }
                DebugWorkerCommand::StepOver(thread_id) => {
                    let _ = client.step_over(thread_id);
                }
                DebugWorkerCommand::StepInto(thread_id) => {
                    let _ = client.step_into(thread_id);
                }
                DebugWorkerCommand::StackTrace(thread_id) => {
                    let _ = client.stack_trace(thread_id);
                }
                DebugWorkerCommand::Scopes(frame_id) => {
                    let _ = client.scopes(frame_id);
                }
                DebugWorkerCommand::Variables(variables_reference) => {
                    let _ = client.variables(variables_reference);
                }
                DebugWorkerCommand::Disconnect => {
                    let _ = client.disconnect();
                    break;
                }
            }
        }
    });

    Ok(cmd_tx)
}
