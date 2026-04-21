use crate::core::default_tmux_path;
use crate::terminal::TerminalApp;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppConfig {
    pub tmux_path: String,
    pub refresh_interval_seconds: u64,
    pub terminal_app: TerminalApp,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            tmux_path: default_tmux_path(),
            refresh_interval_seconds: 5,
            terminal_app: TerminalApp::Ghostty,
        }
    }
}

impl AppConfig {
    pub fn load() -> io::Result<Self> {
        Self::load_from_path(&default_config_path())
    }

    pub fn load_from_path(path: &Path) -> io::Result<Self> {
        match fs::read_to_string(path) {
            Ok(contents) => Ok(Self::parse(&contents)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_to_path(&default_config_path())
    }

    pub fn save_to_path(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, self.serialize())
    }

    pub fn parse(contents: &str) -> Self {
        let mut config = Self::default();

        for line in contents.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            let Some((key, value)) = trimmed.split_once('=') else {
                continue;
            };

            match key.trim() {
                "tmux_path" => config.tmux_path = value.trim().to_string(),
                "refresh_interval_seconds" => {
                    if let Ok(parsed) = value.trim().parse::<u64>() {
                        config.refresh_interval_seconds = parsed.max(3);
                    }
                }
                "terminal_app" => config.terminal_app = TerminalApp::from_config_value(value),
                _ => {}
            }
        }

        config
    }

    pub fn serialize(&self) -> String {
        format!(
            "tmux_path={}\nrefresh_interval_seconds={}\nterminal_app={}\n",
            self.tmux_path,
            self.refresh_interval_seconds,
            self.terminal_app.config_value()
        )
    }
}

pub fn default_config_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".config")
        .join("tmux-monitor-terminal")
        .join("config.txt")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn parse_reads_values_from_disk_format() {
        let parsed = AppConfig::parse(
            "tmux_path=/custom/tmux\nrefresh_interval_seconds=9\nterminal_app=terminal\n",
        );

        assert_eq!(parsed.tmux_path, "/custom/tmux");
        assert_eq!(parsed.refresh_interval_seconds, 9);
        assert_eq!(parsed.terminal_app, TerminalApp::Terminal);
    }

    #[test]
    fn config_round_trips_to_a_file() {
        let path = unique_temp_path("config");
        let expected = AppConfig {
            tmux_path: "/tmp/tmux".to_string(),
            refresh_interval_seconds: 11,
            terminal_app: TerminalApp::ITerm,
        };

        expected.save_to_path(&path).unwrap();
        let restored = AppConfig::load_from_path(&path).unwrap();

        assert_eq!(restored, expected);
        let _ = fs::remove_file(path);
    }

    fn unique_temp_path(prefix: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("tmux-monitor-terminal-{prefix}-{nanos}.txt"))
    }
}
