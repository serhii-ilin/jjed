# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Build & Run

```sh
cargo build                    # compile (zero warnings expected)
cargo run                      # launch the TUI IDE
cargo run -- /path/to/project  # open a Java project
cargo run -- --no-sidebar      # launch without sidebar
```

No test suite or linter is configured yet. `cargo build` with zero warnings is the quality gate.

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

All events (key, mouse, resize) go through `input::keybindings::handle_event()`. No event type is discarded at the dispatch layer.

### Central state: `app::App`

The `App` struct is the single source of truth. It holds all editor buffers, cursor position, UI panel focus, project info, menu state, and build output. Every function that modifies the app takes `&mut App`.

### Key modules

- **`input/keybindings.rs`** (~850 LOC) — All input handling: keyboard per mode (Normal/Insert), mouse clicks (menu bar + dropdown hit-testing), menu navigation, build triggers. This is the largest file and the main dispatch hub.
- **`ui/mod.rs`** — Layout and render order. Layers are drawn bottom-to-top: menubar → sidebar+editor → panel → statusbar → overlays (menu dropdown, command palette, popup).
- **`ui/menubar.rs`** — Split rendering: `draw_bar()` renders the 1-row horizontal bar in its layout rect; `draw_dropdown()` renders the popup overlay using absolute screen coordinates, called as the first overlay after all base widgets.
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
