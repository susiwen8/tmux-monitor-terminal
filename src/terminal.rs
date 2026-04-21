use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalApp {
    Ghostty,
    ITerm,
    Terminal,
}

impl TerminalApp {
    pub fn display_name(&self) -> &'static str {
        match self {
            TerminalApp::Ghostty => "Ghostty",
            TerminalApp::ITerm => "iTerm2",
            TerminalApp::Terminal => "Terminal",
        }
    }

    pub fn fallback_order(&self) -> Vec<TerminalApp> {
        match self {
            TerminalApp::Ghostty => vec![
                TerminalApp::Ghostty,
                TerminalApp::ITerm,
                TerminalApp::Terminal,
            ],
            TerminalApp::ITerm => vec![TerminalApp::ITerm, TerminalApp::Terminal],
            TerminalApp::Terminal => vec![TerminalApp::Terminal],
        }
    }

    pub fn from_config_value(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "iterm" | "iterm2" => TerminalApp::ITerm,
            "terminal" => TerminalApp::Terminal,
            _ => TerminalApp::Ghostty,
        }
    }

    pub fn config_value(&self) -> &'static str {
        match self {
            TerminalApp::Ghostty => "ghostty",
            TerminalApp::ITerm => "iterm",
            TerminalApp::Terminal => "terminal",
        }
    }
}

pub trait ScriptRunner {
    fn run_script(&mut self, script: &[String]) -> Result<(), String>;
}

pub struct ProcessScriptRunner;

impl ScriptRunner for ProcessScriptRunner {
    fn run_script(&mut self, script: &[String]) -> Result<(), String> {
        let mut command = Command::new("/usr/bin/osascript");
        for line in script {
            command.arg("-e").arg(line);
        }
        let output = command.output().map_err(|error| error.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
        }
    }
}

#[derive(Clone, Debug)]
pub struct TerminalLauncher {
    pub terminal_app: TerminalApp,
    pub tmux_path: String,
}

impl TerminalLauncher {
    pub fn attach(&self, session_name: &str) -> Result<TerminalApp, String> {
        let mut runner = ProcessScriptRunner;
        self.attach_with_runner(session_name, &mut runner)
    }

    pub fn attach_with_runner(
        &self,
        session_name: &str,
        runner: &mut dyn ScriptRunner,
    ) -> Result<TerminalApp, String> {
        let command = format!(
            "{} attach -t {}",
            shell_quote(&self.tmux_path),
            shell_quote(session_name)
        );

        let mut last_error = None;
        for candidate in self.terminal_app.fallback_order() {
            let script = script_for_terminal(candidate, &command);
            match runner.run_script(&script) {
                Ok(()) => return Ok(candidate),
                Err(error) => last_error = Some(error),
            }
        }

        Err(last_error.unwrap_or_else(|| "The terminal app could not be controlled.".to_string()))
    }
}

fn script_for_terminal(terminal_app: TerminalApp, command: &str) -> Vec<String> {
    match terminal_app {
        TerminalApp::Ghostty => vec![
            "tell application id \"com.mitchellh.ghostty\"".to_string(),
            "activate".to_string(),
            "set ghosttyConfig to new surface configuration".to_string(),
            format!(
                "set command of ghosttyConfig to \"{}\"",
                applescript_escape(command)
            ),
            "new window with configuration ghosttyConfig".to_string(),
            "end tell".to_string(),
        ],
        TerminalApp::ITerm => vec![
            "tell application id \"com.googlecode.iterm2\"".to_string(),
            "activate".to_string(),
            format!(
                "create window with default profile command \"{}\"",
                applescript_escape(command)
            ),
            "end tell".to_string(),
        ],
        TerminalApp::Terminal => vec![
            "tell application \"Terminal\"".to_string(),
            "activate".to_string(),
            format!("do script \"{}\"", applescript_escape(command)),
            "end tell".to_string(),
        ],
    }
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

fn applescript_escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_preference_order_matches_upstream() {
        assert_eq!(
            TerminalApp::Ghostty.fallback_order(),
            vec![
                TerminalApp::Ghostty,
                TerminalApp::ITerm,
                TerminalApp::Terminal
            ]
        );
        assert_eq!(
            TerminalApp::ITerm.fallback_order(),
            vec![TerminalApp::ITerm, TerminalApp::Terminal]
        );
        assert_eq!(
            TerminalApp::Terminal.fallback_order(),
            vec![TerminalApp::Terminal]
        );
    }

    #[test]
    fn attach_falls_back_until_a_terminal_succeeds() {
        let launcher = TerminalLauncher {
            terminal_app: TerminalApp::Ghostty,
            tmux_path: "/opt/homebrew/bin/tmux".to_string(),
        };
        let mut runner = FakeScriptRunner::new(vec![
            Err("Ghostty missing".to_string()),
            Err("iTerm2 missing".to_string()),
            Ok(()),
        ]);

        let attached_terminal = launcher.attach_with_runner("alpha", &mut runner).unwrap();

        assert_eq!(attached_terminal, TerminalApp::Terminal);
        assert_eq!(runner.invocations.len(), 3);
        assert!(runner.invocations[0][0].contains("ghostty"));
        assert!(runner.invocations[1][0].contains("iterm2"));
        assert!(runner.invocations[2][0].contains("Terminal"));
    }

    struct FakeScriptRunner {
        outcomes: Vec<Result<(), String>>,
        invocations: Vec<Vec<String>>,
    }

    impl FakeScriptRunner {
        fn new(outcomes: Vec<Result<(), String>>) -> Self {
            Self {
                outcomes,
                invocations: Vec::new(),
            }
        }
    }

    impl ScriptRunner for FakeScriptRunner {
        fn run_script(&mut self, script: &[String]) -> Result<(), String> {
            self.invocations.push(script.to_vec());
            self.outcomes.remove(0)
        }
    }
}
