use crate::app::{AppState, InputMode, Mode, SessionPrimaryAction, SettingsField};
use crate::core::SnapshotStatus;

const FOCUS_STYLE: &str = "\u{1b}[1;97;44m";
const READY_STYLE: &str = "\u{1b}[1;30;42m";
const WARNING_STYLE: &str = "\u{1b}[1;30;43m";
const ERROR_STYLE: &str = "\u{1b}[1;97;41m";
const ACTION_STYLE: &str = "\u{1b}[1;30;46m";
const ATTACHED_STYLE: &str = "\u{1b}[1;30;42m";
const IDLE_STYLE: &str = "\u{1b}[1;37;100m";
const RESET_STYLE: &str = "\u{1b}[0m";

pub fn render(state: &AppState, width: u16, height: u16) -> String {
    let outer_width = usize::from(width.max(1));
    let available_height = usize::from(height.max(1));
    let compact_layout = use_compact_layout(outer_width, available_height);
    let header_content_lines = header_lines(state);
    let header_content_height = header_content_lines.len().max(1);
    let header = render_box(
        "Tmux Monitor",
        &header_content_lines,
        outer_width,
        header_content_height,
    );

    let column_gap = 1;
    let left_width = (outer_width - column_gap) / 2;
    let right_width = outer_width - column_gap - left_width;
    let overlay_total_height = overlay_height(state);
    let footer_content_height = 1;
    let footer = render_box(
        "Help",
        &[footer_line(state, compact_layout)],
        outer_width,
        footer_content_height,
    );
    let header_total_height = box_total_height(header_content_height);
    let footer_total_height = box_total_height(footer_content_height);
    let remaining_for_body =
        available_height.saturating_sub(header_total_height + footer_total_height + overlay_total_height);
    let mut screen = Vec::new();
    screen.extend(header);

    if compact_layout {
        let body_content_height = remaining_for_body.saturating_sub(4);
        screen.extend(highlight_focus_box_lines(render_box(
            compact_panel_title(state),
            &compact_panel_lines(state, body_content_height),
            outer_width,
            body_content_height,
        )));
    } else {
        let body_content_height = remaining_for_body.saturating_sub(5);
        let left_panel = highlight_focus_box_lines(render_box(
            "LIVE SESSIONS",
            &session_panel_lines(state),
            left_width,
            body_content_height,
        ));
        let right_panel = highlight_focus_box_lines(render_box(
            right_panel_title(state),
            &right_panel_lines(state),
            right_width,
            body_content_height,
        ));
        screen.extend(join_columns(left_panel, right_panel));
    }

    if let Some((title, lines, content_height)) = overlay_box(state, outer_width) {
        screen.extend(render_box(title, &lines, outer_width, content_height));
    }

    screen.extend(footer);
    format!("\u{1b}[2J\u{1b}[H{}", screen.join("\r\n"))
}

fn metadata_line(session: &crate::core::SessionSummary) -> String {
    let mut parts = vec![
        format!("{}w", session.window_count),
        format!("{}p", session.pane_count),
    ];

    if session.attached_client_count > 0 {
        parts.push(format!("{}c", session.attached_client_count));
    }

    if let Some(primary_command) = session.commands.first() {
        parts.push(primary_command.clone());
    }

    if session.commands.len() > 1 {
        parts.push(format!("+{}", session.commands.len() - 1));
    }

    parts.join(" ")
}

fn header_lines(state: &AppState) -> Vec<String> {
    let mut lines = vec![
        format!(
            "Status: {}",
            styled_status_label(&state.snapshot.status)
        ),
        format!(
            "Sessions: {}  Attached: {}  Panes: {}",
            state.snapshot.session_count(),
            state.snapshot.attached_session_count(),
            state.snapshot.total_pane_count()
        ),
        format!("Last Refresh: {}", state.snapshot.generated_at),
    ];

    if let Some(message) = &state.status_message {
        lines.push(format!("Message: {message}"));
    }

    lines
}

fn session_panel_lines(state: &AppState) -> Vec<String> {
    match state.snapshot.status {
        SnapshotStatus::Ready if state.snapshot.sessions.is_empty() => {
            vec!["tmux is reachable and waiting for sessions.".to_string()]
        }
        SnapshotStatus::Ready => state
            .snapshot
            .sessions
            .iter()
            .enumerate()
            .flat_map(|(index, session)| {
                let pointer = if index == state.selected_index {
                    ">"
                } else {
                    "-"
                };
                let badge = styled_session_badge(
                    session.is_attached(),
                    if index == state.selected_index {
                        Some(FOCUS_STYLE)
                    } else {
                        None
                    },
                );
                let mut lines = vec![
                    format!("{pointer} {} [{}]", session.name, badge),
                    format!("{pointer} {}", metadata_line(session)),
                ];
                if index + 1 < state.snapshot.sessions.len() {
                    lines.push("- ------------------------------".to_string());
                }
                lines
            })
            .collect(),
        SnapshotStatus::NoServer => vec!["No tmux server is running on this machine.".to_string()],
        SnapshotStatus::Unavailable => {
            vec!["The configured tmux binary could not be found.".to_string()]
        }
        SnapshotStatus::Failed => vec![
            state
                .snapshot
                .error_message
                .clone()
                .unwrap_or_else(|| "tmux returned an unexpected error.".to_string()),
        ],
    }
}

fn right_panel_title(state: &AppState) -> &'static str {
    match state.mode {
        Mode::Settings | Mode::Input(InputMode::EditTmuxPath) => "Settings",
        _ => "SELECTED SESSION",
    }
}

fn right_panel_lines(state: &AppState) -> Vec<String> {
    match state.mode {
        Mode::Settings | Mode::Input(InputMode::EditTmuxPath) => settings_lines(state),
        _ => selected_session_lines(state),
    }
}

fn selected_session_lines(state: &AppState) -> Vec<String> {
    let Some(session) = state.selected_session() else {
        return vec!["No session selected.".to_string()];
    };

    let mut lines = vec![
        format!("Name: {}", session.name),
        format!("State: {}", styled_state_value(session.is_attached())),
        format!("Windows: {}", session.window_count),
        format!("Panes: {}", session.pane_count),
        format!("Clients: {}", session.attached_client_count),
        format!(
            "Primary Action: {}",
            match state.primary_action_for_selected() {
                Some(SessionPrimaryAction::Attach) => "Attach",
                Some(SessionPrimaryAction::Detach) => "Detach",
                None => "-",
            }
        ),
        format!(
            "Created At: {}",
            session
                .created_at
                .map(|value| value.to_string())
                .unwrap_or_else(|| "-".to_string())
        ),
        format!(
            "Last Active: {}",
            session
                .last_activity_at
                .map(|value| value.to_string())
                .unwrap_or_else(|| "-".to_string())
        ),
        "Active Commands:".to_string(),
    ];

    if session.commands.is_empty() {
        lines.push("  - none".to_string());
    } else {
        lines.extend(
            session
                .commands
                .iter()
                .map(|command| format!("  - {command}")),
        );
    }

    lines
}

fn settings_lines(state: &AppState) -> Vec<String> {
    vec![
        format!(
            "{} {}: {} seconds",
            selection_prefix(
                state.settings_selected_field,
                SettingsField::RefreshInterval
            ),
            SettingsField::RefreshInterval.label(),
            state.config.refresh_interval_seconds
        ),
        format!(
            "{} {}: {}",
            selection_prefix(
                state.settings_selected_field,
                SettingsField::PreferredTerminal
            ),
            SettingsField::PreferredTerminal.label(),
            state.config.terminal_app.display_name()
        ),
        format!(
            "{} {}: {}",
            selection_prefix(state.settings_selected_field, SettingsField::TmuxPath),
            SettingsField::TmuxPath.label(),
            state.config.tmux_path
        ),
        String::new(),
        "Use Up/Down to select a field.".to_string(),
        "Use Left/Right or [ ] to adjust values.".to_string(),
        "Press Enter to edit or advance the selected field.".to_string(),
        "Press Esc to close settings.".to_string(),
    ]
}

fn selection_prefix(selected: SettingsField, field: SettingsField) -> &'static str {
    if selected == field { ">" } else { " " }
}

fn overlay_box(state: &AppState, width: usize) -> Option<(&'static str, Vec<String>, usize)> {
    let content_height = if width >= 80 { 3 } else { 4 };
    match &state.mode {
        Mode::ConfirmKill => Some((
            "CONFIRM",
            vec![
                "Press Enter to kill the selected session.".to_string(),
                "Press Esc to cancel.".to_string(),
            ],
            content_height,
        )),
        Mode::Input(InputMode::CreateSession) => Some((
            "CREATE SESSION",
            vec![
                "Type a new session name and press Enter.".to_string(),
                format!("Input: {}", state.input_buffer),
            ],
            content_height,
        )),
        Mode::Input(InputMode::EditTmuxPath) => Some((
            "EDIT TMUX PATH",
            vec![
                "Update the tmux executable path and press Enter.".to_string(),
                format!("Input: {}", state.input_buffer),
            ],
            content_height,
        )),
        _ => None,
    }
}

fn overlay_height(state: &AppState) -> usize {
    if overlay_box(state, 80).is_some() {
        box_total_height(2)
    } else {
        0
    }
}

fn box_total_height(content_height: usize) -> usize {
    content_height + 4
}

fn footer_line(state: &AppState, compact_layout: bool) -> String {
    match state.mode {
        Mode::Settings => {
            format!(
                "{} | j/k move field | Left/Right or [ ] adjust | Esc close | q quit",
                styled_action_hint("Enter: Edit field")
            )
        }
        Mode::Input(InputMode::CreateSession) | Mode::Input(InputMode::EditTmuxPath) => {
            format!(
                "{} | Backspace delete | Esc cancel",
                styled_action_hint("Enter: Confirm")
            )
        }
        Mode::ConfirmKill => format!(
            "{} | Esc cancel",
            styled_action_hint("Enter: Confirm kill")
        ),
        Mode::Normal if compact_layout => compact_selected_summary(state),
        Mode::Normal => standard_footer_summary(state),
    }
}

fn compact_panel_title(state: &AppState) -> &'static str {
    match state.mode {
        Mode::Settings | Mode::Input(InputMode::EditTmuxPath) => "Settings",
        _ => "LIVE SESSIONS",
    }
}

fn compact_panel_lines(state: &AppState, content_height: usize) -> Vec<String> {
    match state.mode {
        Mode::Settings | Mode::Input(InputMode::EditTmuxPath) => settings_lines(state),
        _ => compact_session_and_details_lines(state, content_height),
    }
}

fn compact_session_and_details_lines(state: &AppState, content_height: usize) -> Vec<String> {
    let detail_lines = compact_selected_details_lines(state);
    if detail_lines.is_empty() || content_height <= detail_lines.len() {
        return session_panel_lines(state);
    }

    let session_capacity = content_height.saturating_sub(detail_lines.len());
    let mut lines: Vec<String> = session_panel_lines(state)
        .into_iter()
        .take(session_capacity)
        .collect();
    lines.extend(detail_lines);
    lines
}

fn compact_selected_details_lines(state: &AppState) -> Vec<String> {
    let Some(session) = state.selected_session() else {
        return Vec::new();
    };

    let action = match state.primary_action_for_selected() {
        Some(SessionPrimaryAction::Attach) => "Attach",
        Some(SessionPrimaryAction::Detach) => "Detach",
        None => "-",
    };

    vec![
        "SELECTED SESSION".to_string(),
        format!("Name: {}", session.name),
        format!(
            "State: {} | Action: {}",
            if session.is_attached() {
                styled_state_value(true)
            } else {
                styled_state_value(false)
            },
            action
        ),
    ]
}

fn compact_selected_summary(state: &AppState) -> String {
    let Some(_session) = state.selected_session() else {
        return "No session selected | n new | s settings | q quit".to_string();
    };

    let action_hint = match state.primary_action_for_selected() {
        Some(SessionPrimaryAction::Attach) => "Enter: Attach".to_string(),
        Some(SessionPrimaryAction::Detach) => "Enter: Detach".to_string(),
        None => "-".to_string(),
    };

    format!(
        "{} | n new | s settings | q quit",
        styled_action_hint(&action_hint)
    )
}

fn standard_footer_summary(state: &AppState) -> String {
    let action_hint = primary_action_hint(state)
        .map(|text| styled_action_hint(&text))
        .unwrap_or_else(|| styled_action_hint("Enter: Open"));

    format!(
        "{} | j/k move | n new | x kill | s settings | r refresh | q quit",
        action_hint
    )
}

fn status_label(status: &SnapshotStatus) -> &'static str {
    match status {
        SnapshotStatus::Ready => "READY",
        SnapshotStatus::NoServer => "NO SERVER",
        SnapshotStatus::Unavailable => "UNAVAILABLE",
        SnapshotStatus::Failed => "FAILED",
    }
}

fn styled_status_label(status: &SnapshotStatus) -> String {
    let style = match status {
        SnapshotStatus::Ready => READY_STYLE,
        SnapshotStatus::NoServer => WARNING_STYLE,
        SnapshotStatus::Unavailable | SnapshotStatus::Failed => ERROR_STYLE,
    };

    format!("{style}{}{RESET_STYLE}", status_label(status))
}

fn primary_action_hint(state: &AppState) -> Option<String> {
    let session = state.selected_session()?;
    let action = match state.primary_action_for_selected()? {
        SessionPrimaryAction::Attach => "Attach",
        SessionPrimaryAction::Detach => "Detach",
    };
    Some(format!("Enter: {action} {}", session.name))
}

fn use_compact_layout(width: usize, height: usize) -> bool {
    width <= 100 || height <= 24
}

fn highlight_focus_box_lines(lines: Vec<String>) -> Vec<String> {
    lines.into_iter().map(highlight_focus_line).collect()
}

fn highlight_focus_line(line: String) -> String {
    let Some(inner) = line.strip_prefix("| ") else {
        return line;
    };
    let Some(inner) = inner.strip_suffix(" |") else {
        return line;
    };

    if !inner.starts_with("> ") {
        return line;
    }

    format!("| {FOCUS_STYLE}{inner}{RESET_STYLE} |")
}

fn styled_action_hint(value: &str) -> String {
    format!("{ACTION_STYLE}{value}{RESET_STYLE}")
}

fn styled_session_badge(is_attached: bool, restore_style: Option<&str>) -> String {
    let (label, style) = if is_attached {
        ("ATTACHED", ATTACHED_STYLE)
    } else {
        ("IDLE", IDLE_STYLE)
    };

    format!(
        "{style}{label}{}",
        restore_style.unwrap_or(RESET_STYLE)
    )
}

fn styled_state_value(is_attached: bool) -> String {
    let (label, style) = if is_attached {
        ("Attached", ATTACHED_STYLE)
    } else {
        ("Idle", IDLE_STYLE)
    };

    format!("{style}{label}{RESET_STYLE}")
}

fn render_box(title: &str, lines: &[String], width: usize, content_height: usize) -> Vec<String> {
    let inner_width = width.saturating_sub(4).max(1);
    let mut rendered = Vec::new();
    rendered.push(format!("+{}+", "-".repeat(width.saturating_sub(2))));
    rendered.push(format!(
        "| {} |",
        fit_visible(title, inner_width)
    ));
    rendered.push(format!("+{}+", "-".repeat(width.saturating_sub(2))));

    for index in 0..content_height {
        let line = lines.get(index).cloned().unwrap_or_default();
        rendered.push(format!("| {} |", fit_visible(&line, inner_width)));
    }

    rendered.push(format!("+{}+", "-".repeat(width.saturating_sub(2))));
    rendered
}

fn join_columns(left: Vec<String>, right: Vec<String>) -> Vec<String> {
    let total = left.len().max(right.len());
    let left_width = left.first().map(|line| line.len()).unwrap_or_default();
    let right_width = right.first().map(|line| line.len()).unwrap_or_default();

    (0..total)
        .map(|index| {
            let left_line = left
                .get(index)
                .cloned()
                .unwrap_or_else(|| " ".repeat(left_width));
            let right_line = right
                .get(index)
                .cloned()
                .unwrap_or_else(|| " ".repeat(right_width));
            format!("{left_line} {right_line}")
        })
        .collect()
}

fn truncate_visible(value: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }

    let mut output = String::new();
    let mut chars = value.chars().peekable();
    let mut visible = 0_usize;

    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            output.push(ch);
            if matches!(chars.peek(), Some('[')) {
                output.push(chars.next().unwrap());
                while let Some(next) = chars.next() {
                    output.push(next);
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
            continue;
        }

        if visible >= width {
            break;
        }

        output.push(ch);
        visible += 1;

        if visible >= width {
            while let Some('\u{1b}') = chars.peek().copied() {
                output.push(chars.next().unwrap());
                if matches!(chars.peek(), Some('[')) {
                    output.push(chars.next().unwrap());
                    while let Some(next) = chars.next() {
                        output.push(next);
                        if ('@'..='~').contains(&next) {
                            break;
                        }
                    }
                }
            }
            break;
        }
    }

    output
}

fn pad_visible(value: &str, width: usize) -> String {
    let visible = visible_width(value);
    let padding = width.saturating_sub(visible);
    format!("{value}{}", " ".repeat(padding))
}

fn fit_visible(value: &str, width: usize) -> String {
    pad_visible(&truncate_visible(value, width), width)
}

fn visible_width(value: &str) -> usize {
    let mut width = 0_usize;
    let mut chars = value.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            if matches!(chars.peek(), Some('[')) {
                chars.next();
                while let Some(next) = chars.next() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
            }
            continue;
        }
        width += 1;
    }

    width
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::AppState;
    use crate::config::AppConfig;
    use crate::core::{SessionSummary, Snapshot, SnapshotStatus};
    use crate::terminal::TerminalApp;

    #[test]
    fn render_includes_summary_metrics_and_selected_session() {
        let mut state = sample_state();
        state.selected_index = 0;

        let output = render(&state, 120, 30);

        assert!(output.contains("Tmux Monitor"));
        assert!(output.contains("Sessions: 2"));
        assert!(output.contains("Attached: 1"));
        assert!(output.contains("LIVE SESSIONS"));
        assert!(output.contains("SELECTED SESSION"));
        assert!(output.contains("> alpha"));
        assert!(output.contains("- beta"));
        assert!(output.contains("----------------"));
        assert!(output.contains("> 2w 3p 1c vim +1"));
        assert!(output.contains("- 1w 1p node"));
        assert!(output.contains("vim +1"));
        assert!(output.contains("Primary Action: Detach"));
        assert!(output.contains("Active Commands"));
    }

    #[test]
    fn render_shows_empty_state_and_settings_overlay() {
        let mut state = AppState::new(AppConfig::default());
        state.mode = Mode::Settings;

        let output = render(&state, 80, 20);

        assert!(output.contains("Settings"));
        assert!(output.contains("> Refresh Interval"));
        assert!(output.contains("Preferred Terminal"));
        assert!(output.contains("Tmux Path"));
    }

    #[test]
    fn render_respects_terminal_height_and_width() {
        let state = sample_state();

        let output = render(&state, 60, 18);
        let visible = strip_ansi(&output);
        let lines: Vec<&str> = visible.lines().collect();

        assert!(lines.len() <= 18, "rendered {} lines for an 18-line terminal", lines.len());
        assert!(
            lines.iter().all(|line| line.chars().count() <= 60),
            "at least one line exceeded 60 columns"
        );
    }

    #[test]
    fn render_uses_compact_layout_for_80x24_terminals() {
        let state = sample_state();

        let output = render(&state, 80, 24);

        assert!(output.contains("LIVE SESSIONS"));
        assert!(output.contains("SELECTED SESSION"));
        assert!(output.contains("Name: alpha"));
        assert!(output.contains("Action: Detach"));
    }

    #[test]
    fn render_uses_crlf_line_endings_for_terminal_cursor_reset() {
        let state = sample_state();

        let output = render(&state, 80, 24);

        assert!(output.contains("\r\n+"));
        assert!(!output.contains("\u{1b}[H+------------------------------------------------------------------------------+\n|"));
    }

    #[test]
    fn render_highlights_selected_session_lines() {
        let mut state = sample_state();
        state.selected_index = 0;

        let output = render(&state, 80, 24);

        assert!(output.contains("\u{1b}[1;97;44m> alpha [\u{1b}[1;30;42mATTACHED\u{1b}[1;97;44m]"));
        assert!(output.contains("\u{1b}[1;97;44m> 2w 3p 1c vim +1"));
    }

    #[test]
    fn render_highlights_selected_settings_field() {
        let mut state = AppState::new(AppConfig::default());
        state.mode = Mode::Settings;

        let output = render(&state, 80, 20);

        assert!(output.contains("\u{1b}[1;97;44m> Refresh Interval"));
    }

    #[test]
    fn render_styles_ready_status_badge() {
        let state = sample_state();

        let output = render(&state, 80, 24);

        assert!(output.contains("Status: \u{1b}[1;30;42mREADY\u{1b}[0m"));
    }

    #[test]
    fn render_styles_primary_action_hint_in_footer() {
        let state = sample_state();

        let output = render(&state, 80, 24);

        assert!(output.contains("\u{1b}[1;30;46mEnter: Detach\u{1b}[0m"));
    }

    #[test]
    fn render_keeps_full_footer_text_visible_after_ansi_styling() {
        let state = sample_state();

        let output = render(&state, 80, 24);
        let visible = strip_ansi(&output);

        assert!(visible.contains("s settings | q quit"));
    }

    #[test]
    fn render_keeps_compact_footer_visible_for_long_session_names() {
        let mut state = sample_state();
        state.replace_snapshot(Snapshot {
            generated_at: 1_711_000_200,
            status: SnapshotStatus::Ready,
            sessions: vec![SessionSummary {
                id: "$3".to_string(),
                name: "very-long-session-name-for-footer".to_string(),
                window_count: 1,
                pane_count: 1,
                attached_client_count: 0,
                created_at: Some(1_711_000_000),
                last_activity_at: Some(1_711_000_050),
                commands: vec!["bash".to_string()],
            }],
            error_message: None,
        });

        let output = render(&state, 80, 24);
        let visible = strip_ansi(&output);

        assert!(visible.contains("s settings | q quit"));
    }

    #[test]
    fn render_styles_attached_and_idle_badges() {
        let state = sample_state();

        let output = render(&state, 120, 30);

        assert!(output.contains("[\u{1b}[1;30;42mATTACHED\u{1b}[1;97;44m]"));
        assert!(output.contains("[\u{1b}[1;37;100mIDLE\u{1b}[0m]"));
    }

    #[test]
    fn render_styles_state_line_in_selected_session_panel() {
        let state = sample_state();

        let output = render(&state, 120, 30);

        assert!(output.contains("State: \u{1b}[1;30;42mAttached\u{1b}[0m"));
    }

    fn sample_state() -> AppState {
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

    fn strip_ansi(value: &str) -> String {
        let mut output = String::new();
        let mut chars = value.chars().peekable();

        while let Some(ch) = chars.next() {
            if ch == '\u{1b}' {
                if matches!(chars.peek(), Some('[')) {
                    chars.next();
                    while let Some(next) = chars.next() {
                        if ('@'..='~').contains(&next) {
                            break;
                        }
                    }
                }
                continue;
            }
            output.push(ch);
        }

        output
    }
}
