# Tmux Monitor Terminal Design

## Goal

Build a Rust terminal application that brings the core `tmux-monitor` experience into a local terminal session: live tmux session monitoring, quick actions, and lightweight runtime settings.

## Product Scope

The terminal version should preserve the core behavior of the upstream macOS app:

- refresh tmux session snapshots on an interval
- surface aggregate metrics for sessions, attached sessions, and panes
- show per-session summaries with activity ordering and command hints
- support quick actions for attach, detach, kill, and create session
- keep attach behavior aligned with the macOS app by opening a new terminal window instead of replacing the current monitor process

The terminal version intentionally does not include WidgetKit, app-group snapshot sharing, or menu bar integration.

## Behavior To Match

### Snapshot model

The app gathers data from:

- `tmux list-sessions`
- `tmux list-panes -a`
- `tmux list-clients`

Each session summary contains:

- session id and name
- window count
- pane count
- attached client count
- created time
- last activity time
- unique current commands from panes

Sorting follows the existing app:

1. attached sessions first
2. more recently active sessions next
3. then case-insensitive session name

Snapshot status states are:

- `ready`
- `noServer`
- `unavailable`
- `failed`

### Actions

- `attach`: launch a new terminal window and run `tmux attach -t <session>`
- `detach`: run `tmux detach-client -s <session>`
- `kill`: run `tmux kill-session -t <session>`
- `create`: run `tmux new-session -d -s <name>`

Terminal fallback order matches the upstream app:

1. Ghostty
2. iTerm2
3. Terminal

## UX

The app uses a dependency-light full-screen terminal UI built with ANSI rendering and raw keyboard input.

### Main screen

- header with title, status summary, refresh timestamp, and status message
- metric row for sessions, attached sessions, and panes
- scrollable session list with one selected row
- footer with key hints

### Session row

Each row shows:

- session name
- attached or idle badge
- compact metadata line such as `2w 3p 1c vim +1`
- relative activity hint when available

### Modes

- normal mode for navigation and actions
- confirm mode for destructive kill
- input mode for creating a new session
- settings mode for refresh interval, tmux path, and preferred terminal

## Input Model

Normal mode keys:

- `j` / Down: next session
- `k` / Up: previous session
- `r`: refresh now
- `a` or `Enter`: attach if idle, detach if attached
- `n`: create session
- `x`: confirm kill
- `s`: open settings
- `q`: quit

Settings mode keys:

- `[` / `]`: decrease or increase refresh interval
- `t`: cycle preferred terminal
- `p`: edit tmux path
- `Esc`: close settings

Input mode supports basic line editing for session name and tmux path entry.

## Architecture

### `src/core.rs`

Shared tmux data structures, snapshot parsing, sorting, and status mapping.

### `src/config.rs`

Persistent config loading and saving under the user config directory, using a simple line-based format to avoid external dependencies.

### `src/terminal.rs`

Terminal app preference model and AppleScript-based attach launcher.

### `src/app.rs`

Pure application state machine, selection logic, modes, status messages, and intent-to-command transitions.

### `src/ui.rs`

String-based ANSI renderer for the current app state.

### `src/runtime.rs`

Raw terminal lifecycle, input loop, timer ticks, command execution, and app-state orchestration.

## Testing Strategy

The first implementation pass is test-driven and should cover:

- snapshot aggregation and sorting
- error state mapping for no server and unavailable tmux
- primary attach or detach action resolution
- terminal fallback order
- config parsing and persistence
- app state transitions for navigation, create flow, kill confirmation, and settings changes

## Risks

- raw terminal handling can leave the shell in a bad state if exit cleanup is missed
- AppleScript attach flows are macOS-specific and can fail when apps are missing or permissions are denied
- simple ANSI rendering must degrade gracefully on narrower terminals

## Decisions

- prefer zero third-party Rust crates for the first version to stay aligned with the workspace guidance
- keep the UI state machine pure so most behavior remains testable without a live terminal
- keep attach behavior external to preserve the monitor screen in the current terminal
