# Findings Remediation Plan

## Summary

- Planned artifact: `docs/findings-remediation.md`.
- Fix the five audit findings as one bounded remediation pass: search/replace undo correctness, Maven/Gradle Run correctness, real debugger wiring, resilient input-thread shutdown, and zero-warning test/build output.
- Keep the existing architecture intact: `App` remains the state owner, background work stays on threads/channels, and UI behavior is surfaced through existing action/event dispatch.
- Default choices locked for this plan: implement real DAP integration, support plain Java Maven/Gradle Run, and keep placeholder features outside the original findings (`Go to Definition`, `Find Usages`) out of scope for this pass.

## Implementation Changes

### 1. Fix replace-current-match undo/redo semantics — DONE

- Added `EditKind::ReplaceRange { old: String, new: String }` in `src/editor/history.rs`.
- Updated `App::replace_current_match` to record via `ReplaceRange` instead of `ReplaceAll`.
- Updated `App::undo` so `ReplaceRange` removes the new text and inserts the old at the recorded line/col.
- Updated `App::redo` so `ReplaceRange` removes the old text and inserts the new at the recorded line/col.
- Added unit tests: `test_replace_current_match_undo_restores_original`, `test_replace_current_match_redo_reapplies`, `test_replace_current_match_longer_replacement_undo`, `test_replace_current_match_shorter_replacement_undo`, `test_replace_current_match_repeated_cycle`.

### 2. Make Run correct for Maven/Gradle plain Java and Spring Boot -- DONE

- `ProjectInfo::is_spring_boot` now drives run-path selection in `start_run`.
- Added `src/project/java_run.rs` with `discover_main_classes()` that scans `src/main/java` for files containing `public static void main`.
- Added `PaletteMode::RunTarget` and `Action::RunProjectWithMain { main_class: String }` for multi-main-class selection.
- Spring Boot projects: unchanged `spring-boot:run` / `bootRun`.
- Plain Maven: `mvn -q -DskipTests exec:java -Dexec.mainClass=<fqcn>` via `maven::run_main_cmd`.
- Plain Gradle: temporary init script with `jjedRunMain` JavaExec task via `gradle::run_main_cmd`.
- Gradle executable resolution: `./gradlew` when present, otherwise `gradle`. Applied consistently via `gradle_cmd()` helper.
- Zero mains: popup message, no job started.
- Single main: runs directly.
- Multiple mains: command palette in RunTarget mode.

### 3. Replace the debug stub with a real DAP session flow -- DONE

- Added `DebugConfig` to `Config` in `src/config.rs`, populated from `JJED_JAVA_DAP_CMD` and `JJED_JAVA_DAP_ARGS` environment variables.
- Extended `DebugState` in `src/debug/state.rs` with: `active_thread_id`, `selected_main_class`, `last_error`, `worker_tx: Option<Sender<DebugWorkerCommand>>`.
- Added `DebugWorkerCommand` enum: `Continue`, `StepOver`, `StepInto`, `Disconnect`.
- Added `src/debug/worker.rs` with `start_debug_worker()` that spawns adapter, initializes, sets breakpoints, launches, then splits stdout to a reader thread and retains the client for sending requests in the worker thread.
- Added `DebugClient::take_reader()` to extract stdout from the child process while keeping stdin in the client for sending DAP requests.
- `DebugStart` in `src/actions.rs` validates adapter availability (`Config.debug.adapter_cmd`), discovers main class via `java_run::discover_main_classes`, collects breakpoints from open buffers, starts the debug worker, and stores `worker_tx` in `DebugState`.
- `DebugStop` calls `debug.reset()` which sends `Disconnect` to the worker and clears all state.
- `DebugContinue`/`DebugStepOver`/`DebugStepInto` send real `DebugWorkerCommand` messages through `debug.worker_tx`, which the worker thread relays as actual DAP requests (`continue`, `next`, `stepIn`).
- DAP events handled in `handle_debug_message`: `stopped` stores `active_thread_id`, `continued` clears `current_line`, `terminated`/`exited` close session, errors surfaced in debug panel.
- Missing adapter or launch failure: app stays stable with clear error message.

### 4. Make input-thread failure non-fatal and non-blocking -- DONE

- Added `AppEvent::InputError(String)` to `src/event.rs`.
- Replaced panic points in `spawn_event_poller()`: `event::poll()` and `event::read()` errors now send `InputError` and exit the thread.
- `handle_event` in `src/input/keybindings.rs` handles `InputError` by setting `app.ui.running = false` for clean shutdown.
- Input thread exits gracefully; terminal teardown proceeds normally via existing main-loop cleanup.

### 5. Restore warning-free quality gate -- DONE

- All new code compiles with zero warnings.
- `cargo build`: 0 warnings, 0 errors.
- `cargo test`: 403 passed, 0 failed, 0 warnings.

### 6. Replace the Terminal placeholder with a real embedded shell -- DONE

- Added `src/terminal.rs` with a PTY-backed terminal worker using `portable-pty` and `vt100`.
- Added `TerminalState`, `TerminalStatus`, and `TerminalCommand` to keep PTY lifecycle, screen state, and input routing inside `App`.
- Added `AppEvent::TerminalOutput(Vec<u8>)` and `AppEvent::TerminalExit(String)` so terminal output and shutdown flow through the existing event loop.
- The terminal starts lazily when the `Terminal` bottom-panel tab is selected and uses the opened project root as its working directory when a project is available.
- Resizes now propagate both to the local screen parser and to the PTY.
- Bottom-panel terminal focus now checks app-global shortcuts first and routes the remaining terminal-editing keys to the PTY instead of treating every key as UI navigation.
- Terminal-safe panel switching is available via `Alt+Left` / `Alt+Right` while focused in the terminal tab.
- Terminal startup now uses platform-aware shell selection (`SHELL`/POSIX fallbacks on macOS and Linux, `COMSPEC`/PowerShell fallback on Windows).
- The panel now renders the parsed terminal screen instead of placeholder text, and the status bar reflects terminal focus.

## Public API / Type Changes

- Add `EditKind::ReplaceRange { old: String, new: String }`.
- Add a run-target discovery abstraction in `project/java_run.rs`, returning discovered fully qualified main classes.
- Add `PaletteMode::RunTarget` and `Action::RunProjectWithMain { main_class: String }`.
- Add `AppEvent::InputError(String)`.
- Add `AppEvent::TerminalOutput(Vec<u8>)` and `AppEvent::TerminalExit(String)`.
- Add `Config::debug` / `DebugConfig` with adapter command and argument fields.
- Extend `DebugState` with `active_thread_id`, `selected_main_class`, `last_error`, `worker_tx`.
- Add `DebugWorkerCommand` enum.
- Add `TerminalState`, `TerminalStatus`, and `TerminalCommand`.

## Test Plan

- Added 5 unit tests for replace-current-match undo/redo correctness.
- Added 7 unit tests for Java main-class discovery (no java dir, simple main, packaged main, varargs, no main, multiple mains, excludes test dirs).
- Added unit tests for Gradle wrapper resolution (with/without wrapper, cmd resolution).
- Added unit tests for Maven run commands (run_cmd, run_main_cmd, run_spring_cmd).
- Added debug-state tests (default, reset, status equality).
- Added debug action tests: start-no-adapter (popup shown), start-no-project (popup shown), stop, continue-no-session, step-over-no-session, step-into-no-session.
- Added keybinding tests: shift-f9-no-adapter, f7-step-into-no-session, f8-step-over-no-session.
- Added terminal tests for PTY key encoding, panel focus/input routing, mouse terminal-tab activation, and editor/terminal interaction regressions.
- Added platform-shell-selection tests and terminal-focused global-shortcut regressions.
- Added existing event-thread tests.
- End-to-end verification: `cargo build` and `cargo test` both pass with zero warnings (403 tests).

## Verifiable Acceptance Criteria

- Replacing one search match and pressing undo restores the original full buffer contents, not just the replaced token, and redo reapplies only that same range.
- `Run Project` succeeds for a plain Maven or Gradle Java project with exactly one runnable main class and does not invoke Spring Boot commands unless the project is detected as Spring Boot.
- `Run Project` on a plain Java project with multiple runnable mains prompts for a target instead of failing silently or choosing arbitrarily.
- Gradle projects without `gradlew` still build/test/run via `gradle`, matching project detection behavior.
- Starting a debug session with a configured adapter creates a live session, honors breakpoints, updates the current execution line in the editor, and populates stack frames and variables in the Debug panel.
- Starting a debug session without an adapter command leaves the app stable and shows an explicit error instead of entering a fake running state.
- An input-thread read failure causes a clean app shutdown path and terminal restoration; it must not leave the UI blocked waiting on `recv()`.
- Selecting the `Terminal` tab starts an interactive embedded shell, renders terminal output in the bottom panel, resizes with the UI, and accepts focused keyboard input.
- `cargo build` and `cargo test` are both clean and warning-free after the changes.

## Assumptions and Defaults

- The plan file lives at `docs/findings-remediation.md`.
- Debug adapter configuration is environment-driven for this pass; no persisted config file format is introduced.
- Plain Java Run support is limited to detected top-level `main` classes in project source code and does not add arbitrary custom launch configuration editing.
- Placeholder features outside the reported findings remain unchanged in this pass, except that the bottom-panel `Terminal` tab is now implemented as a PTY-backed embedded shell.
