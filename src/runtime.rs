use crate::app::{AppCommand, AppState, KeyEvent, should_preserve_status_message};
use crate::config::AppConfig;
use crate::core::{CommandResult, ProcessTmuxCommandRunner, SnapshotService, TmuxCommandRunner};
use crate::terminal::TerminalLauncher;
use crate::ui;
use std::io::{self, Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub fn run() -> Result<(), String> {
    let config = AppConfig::load().map_err(|error| error.to_string())?;
    let mut state = AppState::new(config);
    let _guard = TerminalGuard::enter()?;
    let input_receiver = spawn_input_thread();

    refresh_snapshot(&mut state);
    render_state(&state)?;

    let mut last_refresh = Instant::now();

    loop {
        match input_receiver.recv_timeout(Duration::from_millis(100)) {
            Ok(key) => {
                if let Some(command) = state.handle_key(key) {
                    execute_command(command, &mut state);
                }
                if state.should_quit {
                    break;
                }
                render_state(&state)?;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        if last_refresh.elapsed()
            >= Duration::from_secs(state.config.refresh_interval_seconds.max(3))
        {
            refresh_snapshot(&mut state);
            render_state(&state)?;
            last_refresh = Instant::now();
        }
    }

    Ok(())
}

pub fn usage() -> &'static str {
    "tmux-monitor-terminal\n\nUsage:\n  tmux-monitor-terminal\n  tmux-monitor-terminal --help\n\nKeys:\n  j/k or arrows  Move selection\n  Enter or a     Attach or detach selected session\n  n              Create session\n  x              Kill session with confirmation\n  s              Open settings\n  r              Refresh now\n  q              Quit\n\nSettings:\n  Up/Down        Select a field\n  Left/Right     Adjust the selected field\n  [ / ]          Adjust the selected field\n  Enter          Edit tmux path or advance the selected setting\n  Esc            Close settings"
}

fn refresh_snapshot(state: &mut AppState) {
    let runner = ProcessTmuxCommandRunner::new(state.config.tmux_path.clone());
    let snapshot = SnapshotService::new(runner).load_snapshot(now_epoch_seconds());
    state.replace_snapshot(snapshot.clone());

    if let Some(error_message) = snapshot.error_message {
        state.status_message = Some(error_message);
    } else if matches!(snapshot.status, crate::core::SnapshotStatus::NoServer) {
        if !should_preserve_status_message(state.status_message.as_deref()) {
            state.status_message = Some("tmux server is not running.".to_string());
        }
    } else if !should_preserve_status_message(state.status_message.as_deref()) {
        state.status_message = None;
    }
}

fn execute_command(command: AppCommand, state: &mut AppState) {
    match command {
        AppCommand::Refresh => refresh_snapshot(state),
        AppCommand::Attach(session_name) => {
            let launcher = TerminalLauncher {
                terminal_app: state.config.terminal_app,
                tmux_path: state.config.tmux_path.clone(),
            };
            match launcher.attach(&session_name) {
                Ok(terminal) => {
                    state.status_message = Some(format!(
                        "Opening {session_name} in {}.",
                        terminal.display_name()
                    ));
                    refresh_snapshot(state);
                }
                Err(error) => state.status_message = Some(error),
            }
        }
        AppCommand::Detach(session_name) => {
            let tmux_path = state.config.tmux_path.clone();
            run_tmux_command(
                &tmux_path,
                vec![
                    "detach-client".to_string(),
                    "-s".to_string(),
                    session_name.clone(),
                ],
                state,
                format!("Detached clients from {session_name}."),
            );
        }
        AppCommand::Kill(session_name) => {
            let tmux_path = state.config.tmux_path.clone();
            run_tmux_command(
                &tmux_path,
                vec![
                    "kill-session".to_string(),
                    "-t".to_string(),
                    session_name.clone(),
                ],
                state,
                format!("Killed {session_name}."),
            );
        }
        AppCommand::CreateSession(session_name) => {
            let tmux_path = state.config.tmux_path.clone();
            run_tmux_command(
                &tmux_path,
                vec![
                    "new-session".to_string(),
                    "-d".to_string(),
                    "-s".to_string(),
                    session_name.clone(),
                ],
                state,
                format!("Created {session_name}."),
            );
        }
        AppCommand::SaveConfig => match state.config.save() {
            Ok(()) => {
                state.status_message = Some("Saved settings.".to_string());
                refresh_snapshot(state);
            }
            Err(error) => state.status_message = Some(error.to_string()),
        },
    }
}

fn run_tmux_command(
    tmux_path: &str,
    arguments: Vec<String>,
    state: &mut AppState,
    success_message: String,
) {
    let runner = ProcessTmuxCommandRunner::new(tmux_path.to_string());
    match runner.run(&arguments) {
        Ok(CommandResult { exit_code: 0, .. }) => {
            state.status_message = Some(success_message);
            refresh_snapshot(state);
        }
        Ok(result) => {
            state.status_message = Some(if result.stderr.trim().is_empty() {
                "tmux command failed.".to_string()
            } else {
                result.stderr.trim().to_string()
            });
        }
        Err(_) => {
            state.status_message = Some("tmux command could not be launched.".to_string());
        }
    }
}

fn render_state(state: &AppState) -> Result<(), String> {
    let (width, height) = terminal_size().unwrap_or((100, 30));
    let frame = ui::render(state, width, height);
    let mut stdout = io::stdout();
    stdout
        .write_all(frame.as_bytes())
        .map_err(|error| error.to_string())?;
    stdout.flush().map_err(|error| error.to_string())
}

fn terminal_size() -> Result<(u16, u16), String> {
    let output = Command::new("stty")
        .arg("size")
        .stdin(Stdio::inherit())
        .output()
        .map_err(|error| error.to_string())?;
    let content = String::from_utf8_lossy(&output.stdout);
    let mut parts = content.split_whitespace();
    let rows: u16 = parts
        .next()
        .ok_or_else(|| "missing terminal rows".to_string())?
        .parse::<u16>()
        .map_err(|error| error.to_string())?;
    let columns: u16 = parts
        .next()
        .ok_or_else(|| "missing terminal columns".to_string())?
        .parse::<u16>()
        .map_err(|error| error.to_string())?;
    Ok((columns, rows))
}

fn spawn_input_thread() -> Receiver<KeyEvent> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let stdin = io::stdin();
        let mut handle = stdin.lock();
        let mut buffer = [0_u8; 1];

        loop {
            match handle.read(&mut buffer) {
                Ok(0) => {
                    thread::sleep(Duration::from_millis(10));
                }
                Ok(_) => {
                    if let Some(event) = parse_key_event(buffer[0], &mut handle) {
                        if sender.send(event).is_err() {
                            break;
                        }
                    }
                }
                Err(_) => break,
            }
        }
    });
    receiver
}

fn parse_key_event(first: u8, reader: &mut dyn Read) -> Option<KeyEvent> {
    match first {
        b'\n' | b'\r' => Some(KeyEvent::Enter),
        8 | 127 => Some(KeyEvent::Backspace),
        27 => {
            let mut next = [0_u8; 1];
            if reader.read(&mut next).ok()? == 0 {
                return Some(KeyEvent::Esc);
            }
            if next[0] != b'[' {
                return Some(KeyEvent::Esc);
            }
            let mut code = [0_u8; 1];
            if reader.read(&mut code).ok()? == 0 {
                return Some(KeyEvent::Esc);
            }
            match code[0] {
                b'A' => Some(KeyEvent::Up),
                b'B' => Some(KeyEvent::Down),
                b'C' => Some(KeyEvent::Right),
                b'D' => Some(KeyEvent::Left),
                _ => Some(KeyEvent::Esc),
            }
        }
        byte => Some(KeyEvent::Char(byte as char)),
    }
}

fn now_epoch_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

struct TerminalGuard {
    saved_mode: String,
}

impl TerminalGuard {
    fn enter() -> Result<Self, String> {
        let saved_mode = String::from_utf8_lossy(
            &Command::new("stty")
                .arg("-g")
                .stdin(Stdio::inherit())
                .output()
                .map_err(|error| error.to_string())?
                .stdout,
        )
        .trim()
        .to_string();

        Command::new("stty")
            .args(["raw", "-echo", "min", "0", "time", "1"])
            .stdin(Stdio::inherit())
            .status()
            .map_err(|error| error.to_string())?;

        let mut stdout = io::stdout();
        stdout
            .write_all(b"\x1b[?1049h\x1b[?25l")
            .map_err(|error| error.to_string())?;
        stdout.flush().map_err(|error| error.to_string())?;

        Ok(Self { saved_mode })
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = Command::new("stty")
            .arg(&self.saved_mode)
            .stdin(Stdio::inherit())
            .status();
        let mut stdout = io::stdout();
        let _ = stdout.write_all(b"\x1b[?25h\x1b[?1049l");
        let _ = stdout.flush();
    }
}
