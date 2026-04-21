# Tmux Monitor Terminal Implementation Plan

> **For agentic workers:** REQUIRED: Use superpowers:subagent-driven-development (if subagents available) or superpowers:executing-plans to implement this plan. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a Rust terminal app that monitors local tmux sessions and exposes attach, detach, create, kill, refresh, and settings workflows similar to the upstream `tmux-monitor` app.

**Architecture:** The implementation uses a small binary crate with pure Rust core modules for snapshot parsing, config persistence, action routing, and app state. The terminal UI is rendered with ANSI escape sequences and a raw-input event loop so the app remains dependency-light and most behavior stays unit-testable.

**Tech Stack:** Rust standard library, Cargo test, tmux subprocesses, macOS `osascript`, ANSI terminal control

---

## Chunk 1: Project Skeleton And Core Snapshot Tests

### Task 1: Create the crate layout

**Files:**
- Create: `Cargo.toml`
- Create: `src/lib.rs`
- Create: `src/main.rs`
- Create: `src/core.rs`
- Create: `src/config.rs`
- Create: `src/terminal.rs`
- Create: `src/app.rs`
- Create: `src/ui.rs`
- Create: `src/runtime.rs`

- [ ] **Step 1: Create the minimal crate manifest and empty module layout**
- [ ] **Step 2: Run `cargo test` and confirm the crate compiles with placeholder tests only**

### Task 2: Lock snapshot behavior with failing tests

**Files:**
- Modify: `src/core.rs`

- [ ] **Step 1: Write a failing test for snapshot aggregation across sessions, panes, and clients**
- [ ] **Step 2: Run `cargo test core::tests::snapshot_aggregates_tmux_rows` and confirm it fails for the expected missing behavior**
- [ ] **Step 3: Write minimal parsing and aggregation code**
- [ ] **Step 4: Re-run the focused test and confirm it passes**
- [ ] **Step 5: Add tests for `noServer` and `unavailable` state mapping**
- [ ] **Step 6: Run the focused tests and confirm they pass**

## Chunk 2: Config, Terminal Preference, And State Machine

### Task 3: Lock terminal preference behavior

**Files:**
- Modify: `src/terminal.rs`

- [ ] **Step 1: Write failing tests for terminal display names and fallback order**
- [ ] **Step 2: Run `cargo test terminal::tests` and confirm the failures are correct**
- [ ] **Step 3: Implement `TerminalApp` and `TerminalLauncher` helpers**
- [ ] **Step 4: Re-run `cargo test terminal::tests` and confirm it passes**

### Task 4: Lock config round-trip behavior

**Files:**
- Modify: `src/config.rs`

- [ ] **Step 1: Write failing tests for config parsing, defaults, and persistence**
- [ ] **Step 2: Run `cargo test config::tests` and confirm the failures are correct**
- [ ] **Step 3: Implement minimal config read and write support**
- [ ] **Step 4: Re-run `cargo test config::tests` and confirm it passes**

### Task 5: Lock UI state transitions

**Files:**
- Modify: `src/app.rs`

- [ ] **Step 1: Write failing tests for selection, attach or detach action choice, kill confirmation, and create mode transitions**
- [ ] **Step 2: Run `cargo test app::tests` and confirm the failures are correct**
- [ ] **Step 3: Implement the minimal pure state machine**
- [ ] **Step 4: Re-run `cargo test app::tests` and confirm it passes**

## Chunk 3: Rendering And Runtime Wiring

### Task 6: Lock renderer output for the main screen

**Files:**
- Modify: `src/ui.rs`

- [ ] **Step 1: Write failing tests for rendering summary metrics, session rows, and empty-state content**
- [ ] **Step 2: Run `cargo test ui::tests` and confirm the failures are correct**
- [ ] **Step 3: Implement the minimal string renderer**
- [ ] **Step 4: Re-run `cargo test ui::tests` and confirm it passes**

### Task 7: Wire runtime loop and command execution

**Files:**
- Modify: `src/runtime.rs`
- Modify: `src/main.rs`

- [ ] **Step 1: Add a small runtime integration test for command intent translation where possible**
- [ ] **Step 2: Run the focused runtime test and confirm it fails for missing wiring**
- [ ] **Step 3: Implement raw terminal setup, event polling, refresh ticks, and action execution**
- [ ] **Step 4: Re-run the focused runtime test and `cargo test` and confirm they pass**

## Chunk 4: End-To-End Verification

### Task 8: Verify the app binary

**Files:**
- Modify: `README.md`

- [ ] **Step 1: Add usage documentation and key bindings**
- [ ] **Step 2: Run `cargo test`**
- [ ] **Step 3: Run `cargo run -- --help`**
- [ ] **Step 4: Run the binary against the local tmux environment for a smoke test**
- [ ] **Step 5: Record remaining risks if any runtime paths cannot be fully verified**
