# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Build & Run

```sh
cargo build                    # compile (zero warnings expected)
cargo run                      # launch the TUI IDE
cargo run -- /path/to/project  # open a Java project
cargo run -- --no-sidebar      # launch without sidebar
cargo lint                     # clippy sweep on all targets/features
cargo lint-strict              # clippy with warnings denied
cargo audit-check              # RustSec advisory scan for dependencies
cargo deny-check               # dependency policy scan (advisories, bans, licenses, sources)
cargo +nightly miri test       # nightly-only UB-focused test pass via Miri
```

Quality checks are local-first. `cargo build` must pass cleanly, `cargo lint` is the main lint sweep, `cargo lint-strict` is available once the Clippy backlog is paid down, `cargo audit-check` and `cargo deny-check` cover dependency risk, and `cargo +nightly miri test` is available for slower nightly-only runtime validation.

`cargo +nightly miri test` is slower than normal tests and works best as a targeted bug-hunting pass instead of on every small edit.

## Architecture

**jjed** is a terminal IDE for Java. Single binary, ~3500 LOC Rust.

### Data flow

```
crossterm events → mpsc channel → main loop → input::keybindings::handle_event()
                                                      ↓
                                               mutates App struct
                                                      ↓
                                           ui::draw() re-renders frame
```

All events (key, mouse, resize, debug messages, terminal output) go through `input::keybindings::handle_event()`. No event type is discarded at the dispatch layer.

### Central state: `app::App`

The `App` struct is the single source of truth. It holds all editor buffers, cursor position, UI panel focus, project info, menu state, build output, debug state, and terminal state. Every function that modifies the app takes `&mut App`.

### Key modules

- **`input/keybindings.rs`** (~850 LOC) — All input handling: keyboard per mode (Normal/Insert), mouse clicks (menu bar + dropdown hit-testing), menu navigation, build triggers. This is the largest file and the main dispatch hub.
- **`ui/mod.rs`** — Layout and render order. Layers are drawn bottom-to-top: menubar → sidebar+editor → panel → statusbar → overlays (menu dropdown, command palette, popup).
- **`ui/menubar.rs`** — Split rendering: `draw_bar()` renders the 1-row horizontal bar in its layout rect; `draw_dropdown()` renders the popup overlay using absolute screen coordinates, called as the first overlay after all base widgets.
- **`terminal.rs`** — Embedded shell support. Owns PTY worker startup, terminal screen parsing, resize forwarding, and key-to-byte encoding for the bottom `Terminal` tab.
- **`editor/buffer.rs`** — `Rope`-backed text storage with tree-sitter parsing on every edit.
- **`editor/syntax.rs`** — Walks tree-sitter parse tree, maps node kinds to `HighlightKind` enum.
- **`project/`** — `detector.rs` finds Maven/Gradle by checking for `pom.xml`/`build.gradle`. `maven.rs` and `gradle.rs` build `Command` structs and parse compiler errors into `Diagnostic` structs.

### Borrow checker pattern

`App` owns both the cursor and the buffers. To mutate a buffer you call `app.current_buffer_mut()`, but you can't read `app.cursor.line` while that borrow is active. The pattern is:

```rust
let line = app.cursor.line;   // read into local FIRST
let col = app.cursor.col;
if let Some(buf) = app.current_buffer_mut() {
    buf.insert_char(line, col, ch);
}
```

### Popup state machine

Popups are `Option<Popup>` on `App`. Handlers call `app.popup.take()` to own it, match on the variant, and either consume it or re-assign with `app.popup = Some(...)`. Confirm dialogs use a `ConfirmAction` enum instead of closures because closures are not `Clone`.

### Menu rendering

The menu dropdown must overlay the editor area below the menu bar, but the menubar only receives a 1-row-tall `Rect`. The fix: `draw_bar()` renders in the menubar rect, `draw_dropdown()` is called from `ui/mod.rs` with the full screen rect and draws at absolute `y=1`. `dropdown_rect()` computes the absolute position shared between rendering and mouse hit-testing.

### Terminal focus

Input precedence is: popup/command palette/menu, then app-global shortcuts, then the focused panel handler. When the bottom panel is focused on the `Terminal` tab, terminal-editing keys are routed to the PTY only after global shortcuts have had a chance to match. Use `Alt+Left` / `Alt+Right` to switch away from the terminal tab without using the mouse; `F6` still cycles focus across panels.

Terminal startup is platform-aware: macOS/Linux prefer `SHELL` and fall back through common POSIX shells, while Windows prefers `COMSPEC` and otherwise falls back to `powershell.exe`. Char-based global shortcuts are documented as `Ctrl+...`; on macOS they also accept `Command/Super` when the terminal reports that modifier.
