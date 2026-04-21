# tmux-monitor-terminal

Rust terminal version of `tmux-monitor`, built for local tmux session monitoring and quick actions directly inside a terminal window.

## Features

- live tmux snapshot refresh
- session list sorted by attached status and recent activity
- quick attach, detach, create, kill, and refresh actions
- macOS attach flow that opens Ghostty, iTerm2, or Terminal in fallback order
- lightweight persisted settings for tmux path, refresh interval, and preferred terminal

## Usage

Run the monitor:

```bash
cargo run
```

Show help:

```bash
cargo run -- --help
```

## Key Bindings

- `j` / Down: move to the next session
- `k` / Up: move to the previous session
- `Enter` or `a`: attach if idle, detach if attached
- `r`: refresh now
- `n`: create a session
- `x`: kill the selected session after confirmation
- `s`: open settings
- `q`: quit

## Settings

Settings are stored at:

```text
~/.config/tmux-monitor-terminal/config.txt
```

Supported keys:

```text
tmux_path=/opt/homebrew/bin/tmux
refresh_interval_seconds=5
terminal_app=ghostty
```

Inside the app:

- `s` opens settings
- `j/k` or Up/Down selects the current field
- Left/Right or `[`/`]` adjusts the selected field
- `Enter` advances the selected setting, or edits the tmux path field
- `t` jumps to and cycles the preferred terminal
- `p` jumps to tmux path editing
- `Esc` closes settings

## Verification

Run tests:

```bash
cargo test
```

Run the binary:

```bash
cargo run
```
