use std::fs;
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SnapshotStatus {
    Ready,
    NoServer,
    Unavailable,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SessionSummary {
    pub id: String,
    pub name: String,
    pub window_count: usize,
    pub pane_count: usize,
    pub attached_client_count: usize,
    pub created_at: Option<i64>,
    pub last_activity_at: Option<i64>,
    pub commands: Vec<String>,
}

impl SessionSummary {
    pub fn is_attached(&self) -> bool {
        self.attached_client_count > 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub generated_at: i64,
    pub status: SnapshotStatus,
    pub sessions: Vec<SessionSummary>,
    pub error_message: Option<String>,
}

impl Snapshot {
    pub fn empty(status: SnapshotStatus, generated_at: i64, error_message: Option<String>) -> Self {
        Self {
            generated_at,
            status,
            sessions: Vec::new(),
            error_message,
        }
    }

    pub fn session_count(&self) -> usize {
        self.sessions.len()
    }

    pub fn attached_session_count(&self) -> usize {
        self.sessions
            .iter()
            .filter(|session| session.is_attached())
            .count()
    }

    pub fn total_pane_count(&self) -> usize {
        self.sessions.iter().map(|session| session.pane_count).sum()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandLaunchError;

pub trait TmuxCommandRunner {
    fn run(&self, arguments: &[String]) -> Result<CommandResult, CommandLaunchError>;
}

pub struct ProcessTmuxCommandRunner {
    tmux_path: String,
}

impl ProcessTmuxCommandRunner {
    pub fn new(tmux_path: String) -> Self {
        Self { tmux_path }
    }

    pub fn tmux_path(&self) -> &str {
        &self.tmux_path
    }
}

impl TmuxCommandRunner for ProcessTmuxCommandRunner {
    fn run(&self, arguments: &[String]) -> Result<CommandResult, CommandLaunchError> {
        let output = if self.tmux_path.contains('/') {
            Command::new(&self.tmux_path)
                .args(arguments)
                .output()
                .map_err(|_| CommandLaunchError)?
        } else {
            Command::new("/usr/bin/env")
                .arg(&self.tmux_path)
                .args(arguments)
                .output()
                .map_err(|_| CommandLaunchError)?
        };

        Ok(CommandResult {
            exit_code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        })
    }
}

pub struct SnapshotService<R> {
    runner: R,
}

impl<R> SnapshotService<R> {
    pub fn new(runner: R) -> Self {
        Self { runner }
    }
}

impl<R: TmuxCommandRunner> SnapshotService<R> {
    pub fn load_snapshot(&self, now: i64) -> Snapshot {
        let sessions_command = vec![
            "list-sessions".to_string(),
            "-F".to_string(),
            "#{session_id}\t#{session_name}\t#{session_windows}\t#{session_attached}\t#{session_created}\t#{session_activity}".to_string(),
        ];

        let sessions_result = match self.runner.run(&sessions_command) {
            Ok(result) => result,
            Err(_) => {
                return Snapshot::empty(
                    SnapshotStatus::Unavailable,
                    now,
                    Some("tmux command could not be launched.".to_string()),
                );
            }
        };

        if sessions_result.exit_code != 0 {
            if is_no_server(&sessions_result.stderr) {
                return Snapshot::empty(SnapshotStatus::NoServer, now, None);
            }

            return Snapshot::empty(
                SnapshotStatus::Failed,
                now,
                non_empty_trimmed(&sessions_result.stderr),
            );
        }

        let panes_command = vec![
            "list-panes".to_string(),
            "-a".to_string(),
            "-F".to_string(),
            "#{session_id}\t#{session_name}\t#{pane_id}\t#{pane_current_command}\t#{pane_active}"
                .to_string(),
        ];
        let panes_result = match self.runner.run(&panes_command) {
            Ok(result) => result,
            Err(_) => {
                return Snapshot::empty(
                    SnapshotStatus::Unavailable,
                    now,
                    Some("tmux command could not be launched.".to_string()),
                );
            }
        };

        let clients_command = vec![
            "list-clients".to_string(),
            "-F".to_string(),
            "#{session_id}\t#{session_name}\t#{client_name}".to_string(),
        ];
        let clients_result = match self.runner.run(&clients_command) {
            Ok(result) => result,
            Err(_) => {
                return Snapshot::empty(
                    SnapshotStatus::Unavailable,
                    now,
                    Some("tmux command could not be launched.".to_string()),
                );
            }
        };

        if panes_result.exit_code != 0 || clients_result.exit_code != 0 {
            let mut messages = Vec::new();
            if let Some(message) = non_empty_trimmed(&panes_result.stderr) {
                messages.push(message);
            }
            if let Some(message) = non_empty_trimmed(&clients_result.stderr) {
                messages.push(message);
            }

            return Snapshot::empty(
                SnapshotStatus::Failed,
                now,
                if messages.is_empty() {
                    Some("tmux returned an unexpected error.".to_string())
                } else {
                    Some(messages.join("\n"))
                },
            );
        }

        let pane_rows = parse_rows(&panes_result.stdout);
        let client_rows = parse_rows(&clients_result.stdout);

        let mut sessions = parse_rows(&sessions_result.stdout)
            .into_iter()
            .filter_map(|row| {
                if row.len() < 6 {
                    return None;
                }

                let session_id = row[0].clone();
                let matching_panes: Vec<Vec<String>> = pane_rows
                    .iter()
                    .filter(|pane| pane.first() == Some(&session_id))
                    .cloned()
                    .collect();
                let matching_clients: Vec<Vec<String>> = client_rows
                    .iter()
                    .filter(|client| client.first() == Some(&session_id))
                    .cloned()
                    .collect();

                Some(SessionSummary {
                    id: session_id,
                    name: row[1].clone(),
                    window_count: row[2].parse().unwrap_or(0),
                    pane_count: matching_panes.len(),
                    attached_client_count: matching_clients.len(),
                    created_at: parse_epoch(&row[4]),
                    last_activity_at: parse_epoch(&row[5]),
                    commands: unique_commands(&matching_panes),
                })
            })
            .collect::<Vec<_>>();

        sessions.sort_by(compare_sessions);

        Snapshot {
            generated_at: now,
            status: SnapshotStatus::Ready,
            sessions,
            error_message: None,
        }
    }
}

fn parse_rows(output: &str) -> Vec<Vec<String>> {
    output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.split('\t').map(|part| part.to_string()).collect())
        .collect()
}

fn unique_commands(pane_rows: &[Vec<String>]) -> Vec<String> {
    let mut commands = Vec::new();
    for row in pane_rows {
        if row.len() >= 4 {
            let command = row[3].trim();
            if !command.is_empty() && !commands.iter().any(|existing| existing == command) {
                commands.push(command.to_string());
            }
        }
    }
    commands
}

fn parse_epoch(value: &str) -> Option<i64> {
    value.trim().parse().ok()
}

fn is_no_server(stderr: &str) -> bool {
    let lowered = stderr.to_ascii_lowercase();
    lowered.contains("no server running") || lowered.contains("failed to connect to server")
}

fn non_empty_trimmed(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn compare_sessions(left: &SessionSummary, right: &SessionSummary) -> std::cmp::Ordering {
    match right.is_attached().cmp(&left.is_attached()) {
        std::cmp::Ordering::Equal => match right
            .last_activity_at
            .unwrap_or_default()
            .cmp(&left.last_activity_at.unwrap_or_default())
        {
            std::cmp::Ordering::Equal => left
                .name
                .to_ascii_lowercase()
                .cmp(&right.name.to_ascii_lowercase()),
            other => other,
        },
        other => other,
    }
}

pub fn default_tmux_path() -> String {
    [
        "/opt/homebrew/bin/tmux",
        "/usr/local/bin/tmux",
        "/usr/bin/tmux",
    ]
    .into_iter()
    .find(|path| fs::metadata(path).is_ok())
    .unwrap_or("tmux")
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn snapshot_aggregates_tmux_rows() {
        let runner = FakeCommandRunner::new(vec![
            FakeResponse::success(
                vec![
                    "list-sessions".into(),
                    "-F".into(),
                    "#{session_id}\t#{session_name}\t#{session_windows}\t#{session_attached}\t#{session_created}\t#{session_activity}".into(),
                ],
                "$1\talpha\t2\t1\t1711000000\t1711000050\n$2\tbeta\t1\t0\t1711000100\t1711000200\n",
            ),
            FakeResponse::success(
                vec![
                    "list-panes".into(),
                    "-a".into(),
                    "-F".into(),
                    "#{session_id}\t#{session_name}\t#{pane_id}\t#{pane_current_command}\t#{pane_active}".into(),
                ],
                "$1\talpha\t%1\tvim\t1\n$1\talpha\t%2\tzsh\t0\n$2\tbeta\t%3\tnode\t1\n",
            ),
            FakeResponse::success(
                vec![
                    "list-clients".into(),
                    "-F".into(),
                    "#{session_id}\t#{session_name}\t#{client_name}".into(),
                ],
                "$1\talpha\t/dev/ttys001\n",
            ),
        ]);

        let snapshot = SnapshotService::new(runner).load_snapshot(1_711_000_200);

        assert_eq!(snapshot.status, SnapshotStatus::Ready);
        assert_eq!(snapshot.session_count(), 2);
        assert_eq!(snapshot.attached_session_count(), 1);
        assert_eq!(snapshot.total_pane_count(), 3);
        assert_eq!(
            snapshot
                .sessions
                .iter()
                .map(|session| session.name.as_str())
                .collect::<Vec<_>>(),
            vec!["alpha", "beta"]
        );
        assert_eq!(
            snapshot.sessions[0].commands,
            vec!["vim".to_string(), "zsh".to_string()]
        );
    }

    #[test]
    fn no_server_running_maps_to_empty_snapshot() {
        let runner = FakeCommandRunner::new(vec![FakeResponse::exit_failure(
            vec![
                "list-sessions".into(),
                "-F".into(),
                "#{session_id}\t#{session_name}\t#{session_windows}\t#{session_attached}\t#{session_created}\t#{session_activity}".into(),
            ],
            "",
            "no server running on /private/tmp/tmux-501/default",
        )]);

        let snapshot = SnapshotService::new(runner).load_snapshot(1_711_000_200);

        assert_eq!(snapshot.status, SnapshotStatus::NoServer);
        assert!(snapshot.sessions.is_empty());
    }

    #[test]
    fn launch_failure_maps_to_unavailable_snapshot() {
        let runner = FakeCommandRunner::new(vec![FakeResponse::launch_failure(vec![
            "list-sessions".into(),
            "-F".into(),
            "#{session_id}\t#{session_name}\t#{session_windows}\t#{session_attached}\t#{session_created}\t#{session_activity}".into(),
        ])]);

        let snapshot = SnapshotService::new(runner).load_snapshot(1_711_000_200);

        assert_eq!(snapshot.status, SnapshotStatus::Unavailable);
        assert_eq!(
            snapshot.error_message.as_deref(),
            Some("tmux command could not be launched.")
        );
    }

    struct FakeCommandRunner {
        responses: Vec<FakeResponse>,
        index: Cell<usize>,
    }

    impl FakeCommandRunner {
        fn new(responses: Vec<FakeResponse>) -> Self {
            Self {
                responses,
                index: Cell::new(0),
            }
        }
    }

    impl TmuxCommandRunner for FakeCommandRunner {
        fn run(&self, arguments: &[String]) -> Result<CommandResult, CommandLaunchError> {
            let current = self.index.get();
            let response = self
                .responses
                .get(current)
                .unwrap_or_else(|| panic!("missing fake response for {arguments:?}"));
            self.index.set(current + 1);

            assert_eq!(response.command(), arguments);

            match response {
                FakeResponse::Success { stdout, stderr, .. } => Ok(CommandResult {
                    exit_code: 0,
                    stdout: stdout.clone(),
                    stderr: stderr.clone(),
                }),
                FakeResponse::ExitFailure { stdout, stderr, .. } => Ok(CommandResult {
                    exit_code: 1,
                    stdout: stdout.clone(),
                    stderr: stderr.clone(),
                }),
                FakeResponse::LaunchFailure { .. } => Err(CommandLaunchError),
            }
        }
    }

    enum FakeResponse {
        Success {
            command: Vec<String>,
            stdout: String,
            stderr: String,
        },
        ExitFailure {
            command: Vec<String>,
            stdout: String,
            stderr: String,
        },
        LaunchFailure {
            command: Vec<String>,
        },
    }

    impl FakeResponse {
        fn success(command: Vec<String>, stdout: &str) -> Self {
            Self::Success {
                command,
                stdout: stdout.to_string(),
                stderr: String::new(),
            }
        }

        fn exit_failure(command: Vec<String>, stdout: &str, stderr: &str) -> Self {
            Self::ExitFailure {
                command,
                stdout: stdout.to_string(),
                stderr: stderr.to_string(),
            }
        }

        fn launch_failure(command: Vec<String>) -> Self {
            Self::LaunchFailure { command }
        }

        fn command(&self) -> &[String] {
            match self {
                FakeResponse::Success { command, .. }
                | FakeResponse::ExitFailure { command, .. }
                | FakeResponse::LaunchFailure { command } => command,
            }
        }
    }
}
