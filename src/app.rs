use crate::config::AppConfig;
use crate::core::{SessionSummary, Snapshot, SnapshotStatus};
use crate::terminal::TerminalApp;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionPrimaryAction {
    Attach,
    Detach,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputMode {
    CreateSession,
    EditTmuxPath,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Normal,
    ConfirmKill,
    Input(InputMode),
    Settings,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyEvent {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Esc,
    Backspace,
    Char(char),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppCommand {
    Refresh,
    Attach(String),
    Detach(String),
    Kill(String),
    CreateSession(String),
    SaveConfig,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsField {
    RefreshInterval,
    PreferredTerminal,
    TmuxPath,
}

impl SettingsField {
    pub fn label(&self) -> &'static str {
        match self {
            SettingsField::RefreshInterval => "Refresh Interval",
            SettingsField::PreferredTerminal => "Preferred Terminal",
            SettingsField::TmuxPath => "Tmux Path",
        }
    }

    fn next(self) -> Self {
        match self {
            SettingsField::RefreshInterval => SettingsField::PreferredTerminal,
            SettingsField::PreferredTerminal => SettingsField::TmuxPath,
            SettingsField::TmuxPath => SettingsField::TmuxPath,
        }
    }

    fn previous(self) -> Self {
        match self {
            SettingsField::RefreshInterval => SettingsField::RefreshInterval,
            SettingsField::PreferredTerminal => SettingsField::RefreshInterval,
            SettingsField::TmuxPath => SettingsField::PreferredTerminal,
        }
    }
}

#[derive(Clone, Debug)]
pub struct AppState {
    pub snapshot: Snapshot,
    pub config: AppConfig,
    pub selected_index: usize,
    pub mode: Mode,
    pub settings_selected_field: SettingsField,
    pub status_message: Option<String>,
    pub input_buffer: String,
    pub should_quit: bool,
}

impl AppState {
    pub fn new(config: AppConfig) -> Self {
        Self {
            snapshot: Snapshot::empty(SnapshotStatus::NoServer, 0, None),
            config,
            selected_index: 0,
            mode: Mode::Normal,
            settings_selected_field: SettingsField::RefreshInterval,
            status_message: None,
            input_buffer: String::new(),
            should_quit: false,
        }
    }

    pub fn replace_snapshot(&mut self, snapshot: Snapshot) {
        self.snapshot = snapshot;
        if self.selected_index >= self.snapshot.sessions.len() {
            self.selected_index = self.snapshot.sessions.len().saturating_sub(1);
        }
    }

    pub fn selected_session(&self) -> Option<&SessionSummary> {
        self.snapshot.sessions.get(self.selected_index)
    }

    pub fn primary_action_for_selected(&self) -> Option<SessionPrimaryAction> {
        let session = self.selected_session()?;
        if session.is_attached() {
            Some(SessionPrimaryAction::Detach)
        } else {
            Some(SessionPrimaryAction::Attach)
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Option<AppCommand> {
        match self.mode.clone() {
            Mode::Normal => self.handle_normal_key(key),
            Mode::ConfirmKill => self.handle_confirm_key(key),
            Mode::Input(mode) => self.handle_input_key(mode, key),
            Mode::Settings => self.handle_settings_key(key),
        }
    }

    fn handle_normal_key(&mut self, key: KeyEvent) -> Option<AppCommand> {
        match key {
            KeyEvent::Up | KeyEvent::Char('k') => {
                self.selected_index = self.selected_index.saturating_sub(1);
                None
            }
            KeyEvent::Down | KeyEvent::Char('j') => {
                if self.selected_index + 1 < self.snapshot.sessions.len() {
                    self.selected_index += 1;
                }
                None
            }
            KeyEvent::Char('r') => Some(AppCommand::Refresh),
            KeyEvent::Enter | KeyEvent::Char('a') => {
                let session = self.selected_session()?;
                if session.is_attached() {
                    Some(AppCommand::Detach(session.name.clone()))
                } else {
                    Some(AppCommand::Attach(session.name.clone()))
                }
            }
            KeyEvent::Char('n') => {
                self.mode = Mode::Input(InputMode::CreateSession);
                self.input_buffer.clear();
                None
            }
            KeyEvent::Char('x') => {
                if self.selected_session().is_some() {
                    self.mode = Mode::ConfirmKill;
                }
                None
            }
            KeyEvent::Char('s') => {
                self.settings_selected_field = SettingsField::RefreshInterval;
                self.mode = Mode::Settings;
                None
            }
            KeyEvent::Char('q') => {
                self.should_quit = true;
                None
            }
            _ => None,
        }
    }

    fn handle_confirm_key(&mut self, key: KeyEvent) -> Option<AppCommand> {
        match key {
            KeyEvent::Enter => {
                let session_name = self.selected_session()?.name.clone();
                self.mode = Mode::Normal;
                Some(AppCommand::Kill(session_name))
            }
            KeyEvent::Esc => {
                self.mode = Mode::Normal;
                None
            }
            _ => None,
        }
    }

    fn handle_input_key(&mut self, input_mode: InputMode, key: KeyEvent) -> Option<AppCommand> {
        match key {
            KeyEvent::Char(character) => {
                self.input_buffer.push(character);
                None
            }
            KeyEvent::Backspace => {
                self.input_buffer.pop();
                None
            }
            KeyEvent::Esc => {
                self.input_buffer.clear();
                self.mode = match input_mode {
                    InputMode::CreateSession => Mode::Normal,
                    InputMode::EditTmuxPath => Mode::Settings,
                };
                None
            }
            KeyEvent::Enter => {
                let value = self.input_buffer.trim().to_string();
                self.input_buffer.clear();
                match input_mode {
                    InputMode::CreateSession => {
                        self.mode = Mode::Normal;
                        if value.is_empty() {
                            None
                        } else {
                            Some(AppCommand::CreateSession(value))
                        }
                    }
                    InputMode::EditTmuxPath => {
                        self.mode = Mode::Settings;
                        if !value.is_empty() {
                            self.config.tmux_path = value;
                            Some(AppCommand::SaveConfig)
                        } else {
                            None
                        }
                    }
                }
            }
            _ => None,
        }
    }

    fn handle_settings_key(&mut self, key: KeyEvent) -> Option<AppCommand> {
        match key {
            KeyEvent::Up | KeyEvent::Char('k') => {
                self.settings_selected_field = self.settings_selected_field.previous();
                None
            }
            KeyEvent::Down | KeyEvent::Char('j') => {
                self.settings_selected_field = self.settings_selected_field.next();
                None
            }
            KeyEvent::Left | KeyEvent::Char('[') => self.adjust_selected_setting(-1),
            KeyEvent::Right | KeyEvent::Char(']') => self.adjust_selected_setting(1),
            KeyEvent::Enter => match self.settings_selected_field {
                SettingsField::RefreshInterval => self.adjust_selected_setting(1),
                SettingsField::PreferredTerminal => self.adjust_selected_setting(1),
                SettingsField::TmuxPath => {
                    self.input_buffer = self.config.tmux_path.clone();
                    self.mode = Mode::Input(InputMode::EditTmuxPath);
                    None
                }
            },
            KeyEvent::Char('t') => {
                self.settings_selected_field = SettingsField::PreferredTerminal;
                self.adjust_selected_setting(1)
            }
            KeyEvent::Char('p') => {
                self.settings_selected_field = SettingsField::TmuxPath;
                self.input_buffer = self.config.tmux_path.clone();
                self.mode = Mode::Input(InputMode::EditTmuxPath);
                None
            }
            KeyEvent::Char('s') | KeyEvent::Esc => {
                self.mode = Mode::Normal;
                None
            }
            _ => None,
        }
    }

    fn adjust_selected_setting(&mut self, delta: i32) -> Option<AppCommand> {
        match self.settings_selected_field {
            SettingsField::RefreshInterval => {
                if delta > 0 {
                    self.config.refresh_interval_seconds += delta as u64;
                } else {
                    let magnitude = delta.unsigned_abs() as u64;
                    self.config.refresh_interval_seconds = self
                        .config
                        .refresh_interval_seconds
                        .saturating_sub(magnitude)
                        .max(3);
                }
                Some(AppCommand::SaveConfig)
            }
            SettingsField::PreferredTerminal => {
                self.config.terminal_app = cycle_terminal(self.config.terminal_app, delta);
                Some(AppCommand::SaveConfig)
            }
            SettingsField::TmuxPath => None,
        }
    }
}

fn cycle_terminal(current: TerminalApp, delta: i32) -> TerminalApp {
    let terminals = [
        TerminalApp::Ghostty,
        TerminalApp::ITerm,
        TerminalApp::Terminal,
    ];
    let current_index = terminals
        .iter()
        .position(|terminal| *terminal == current)
        .unwrap_or(0) as i32;
    let offset = if delta >= 0 { 1 } else { -1 };
    let next_index = (current_index + offset).rem_euclid(terminals.len() as i32) as usize;
    terminals[next_index]
}

pub fn should_preserve_status_message(status_message: Option<&str>) -> bool {
    matches!(
        status_message,
        Some(message)
            if message.starts_with("Created ")
                || message.starts_with("Killed ")
                || message.starts_with("Detached ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terminal::TerminalApp;

    #[test]
    fn attached_session_uses_detach_primary_action() {
        let mut state = state_with_sessions();
        state.selected_index = 0;

        assert_eq!(
            state.primary_action_for_selected(),
            Some(SessionPrimaryAction::Detach)
        );
    }

    #[test]
    fn idle_session_uses_attach_primary_action() {
        let mut state = state_with_sessions();
        state.selected_index = 1;

        assert_eq!(
            state.primary_action_for_selected(),
            Some(SessionPrimaryAction::Attach)
        );
    }

    #[test]
    fn down_key_moves_selection() {
        let mut state = state_with_sessions();

        state.handle_key(KeyEvent::Down);

        assert_eq!(state.selected_index, 1);
    }

    #[test]
    fn create_flow_returns_create_command() {
        let mut state = state_with_sessions();

        state.handle_key(KeyEvent::Char('n'));
        state.handle_key(KeyEvent::Char('a'));
        state.handle_key(KeyEvent::Char('l'));
        state.handle_key(KeyEvent::Char('p'));
        state.handle_key(KeyEvent::Char('h'));
        state.handle_key(KeyEvent::Char('a'));
        let command = state.handle_key(KeyEvent::Enter);

        assert_eq!(state.mode, Mode::Normal);
        assert_eq!(
            command,
            Some(AppCommand::CreateSession("alpha".to_string()))
        );
    }

    #[test]
    fn kill_confirmation_requires_second_enter() {
        let mut state = state_with_sessions();

        let first = state.handle_key(KeyEvent::Char('x'));
        let second = state.handle_key(KeyEvent::Enter);

        assert_eq!(first, None);
        assert_eq!(state.mode, Mode::Normal);
        assert_eq!(second, Some(AppCommand::Kill("alpha".to_string())));
    }

    #[test]
    fn settings_shortcuts_mutate_config_and_request_save() {
        let mut state = state_with_sessions();

        state.handle_key(KeyEvent::Char('s'));
        let command = state.handle_key(KeyEvent::Char(']'));

        assert_eq!(state.mode, Mode::Settings);
        assert_eq!(state.config.refresh_interval_seconds, 6);
        assert_eq!(command, Some(AppCommand::SaveConfig));
    }

    #[test]
    fn settings_navigation_cycles_terminal_from_selected_field() {
        let mut state = state_with_sessions();

        state.handle_key(KeyEvent::Char('s'));
        state.handle_key(KeyEvent::Down);
        let command = state.handle_key(KeyEvent::Enter);

        assert_eq!(state.mode, Mode::Settings);
        assert_eq!(state.config.terminal_app, TerminalApp::ITerm);
        assert_eq!(command, Some(AppCommand::SaveConfig));
    }

    #[test]
    fn settings_navigation_enters_tmux_path_edit_mode() {
        let mut state = state_with_sessions();

        state.handle_key(KeyEvent::Char('s'));
        state.handle_key(KeyEvent::Down);
        state.handle_key(KeyEvent::Down);
        let command = state.handle_key(KeyEvent::Enter);

        assert_eq!(command, None);
        assert_eq!(state.mode, Mode::Input(InputMode::EditTmuxPath));
        assert_eq!(state.input_buffer, "/opt/homebrew/bin/tmux");
    }

    #[test]
    fn action_status_messages_are_preserved_for_create_kill_and_detach() {
        assert!(should_preserve_status_message(Some("Created alpha.")));
        assert!(should_preserve_status_message(Some("Killed alpha.")));
        assert!(should_preserve_status_message(Some(
            "Detached clients from alpha."
        )));
        assert!(!should_preserve_status_message(Some(
            "Opening alpha in Ghostty."
        )));
    }

    fn state_with_sessions() -> AppState {
        let mut state = AppState::new(AppConfig {
            tmux_path: "/opt/homebrew/bin/tmux".to_string(),
            refresh_interval_seconds: 5,
            terminal_app: TerminalApp::Ghostty,
        });

        state.replace_snapshot(Snapshot {
            generated_at: 1_711_000_200,
            status: SnapshotStatus::Ready,
            sessions: vec![
                SessionSummary {
                    id: "$1".to_string(),
                    name: "alpha".to_string(),
                    window_count: 2,
                    pane_count: 3,
                    attached_client_count: 1,
                    created_at: Some(1_711_000_000),
                    last_activity_at: Some(1_711_000_050),
                    commands: vec!["vim".to_string(), "zsh".to_string()],
                },
                SessionSummary {
                    id: "$2".to_string(),
                    name: "beta".to_string(),
                    window_count: 1,
                    pane_count: 1,
                    attached_client_count: 0,
                    created_at: Some(1_711_000_010),
                    last_activity_at: Some(1_711_000_100),
                    commands: vec!["node".to_string()],
                },
            ],
            error_message: None,
        });

        state
    }
}
