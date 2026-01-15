//! Configuration management
//!
//! Loads TOML config from (user has priority):
//! 1. Project: .nvim/config.toml
//! 2. User: ~/.config/nvim-mcp/config.toml (priority)

use color_eyre::eyre::Result;
use serde::Deserialize;
use std::path::PathBuf;

/// Main configuration structure
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    pub patterns: PatternsConfig,
    pub hook: HookConfig,
}

/// Pattern matching configuration
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct PatternsConfig {
    /// Patterns for AUTO mode (run + capture + approval)
    pub auto: Vec<String>,
    /// Patterns for INTERACTIVE mode (picker UI)
    pub interactive: Vec<String>,
}

/// Hook behavior configuration
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct HookConfig {
    /// Path to the hook log file
    pub log_path: String,
    /// Keybinding to send output to Claude
    pub send_key: String,
    /// Keybinding to skip/deny
    pub skip_key: String,
}

impl Default for HookConfig {
    fn default() -> Self {
        Self {
            log_path: "/tmp/claude-hook.log".to_string(),
            send_key: "y".to_string(),
            skip_key: "n".to_string(),
        }
    }
}

impl Config {
    /// Load configuration from project and user config files
    /// User config has priority (values override project config)
    pub fn load() -> Result<Self> {
        let mut config = Config::default();

        // Load project config first
        if let Some(path) = Self::find_project_config() {
            if let Ok(project_config) = Self::load_file(&path) {
                config.merge(project_config);
            }
        }

        // Load user config (priority)
        if let Some(path) = Self::user_config_path() {
            if let Ok(user_config) = Self::load_file(&path) {
                config.merge(user_config);
            }
        }

        // Use defaults if no patterns found
        if config.patterns.auto.is_empty() && config.patterns.interactive.is_empty() {
            config.patterns = Self::default_patterns();
        }

        Ok(config)
    }

    /// Merge another config into this one (other takes priority)
    fn merge(&mut self, other: Config) {
        // Extend patterns (don't replace)
        self.patterns.auto.extend(other.patterns.auto);
        self.patterns.interactive.extend(other.patterns.interactive);

        // Hook config: other overrides if non-default
        if other.hook.log_path != HookConfig::default().log_path {
            self.hook.log_path = other.hook.log_path;
        }
        if other.hook.send_key != HookConfig::default().send_key {
            self.hook.send_key = other.hook.send_key;
        }
        if other.hook.skip_key != HookConfig::default().skip_key {
            self.hook.skip_key = other.hook.skip_key;
        }
    }

    /// User config path: ~/.config/nvim-mcp/config.toml
    fn user_config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|p| p.join("nvim-mcp").join("config.toml"))
    }

    /// Find project config by searching up from cwd
    fn find_project_config() -> Option<PathBuf> {
        let mut dir = std::env::current_dir().ok()?;

        loop {
            let config_path = dir.join(".nvim").join("config.toml");
            if config_path.exists() {
                return Some(config_path);
            }

            if !dir.pop() {
                break;
            }
        }

        None
    }

    /// Load config from a TOML file
    fn load_file(path: &PathBuf) -> Result<Config> {
        let content = std::fs::read_to_string(path)?;
        let config: Config = toml::from_str(&content)?;
        Ok(config)
    }

    /// Default patterns when no config is found
    fn default_patterns() -> PatternsConfig {
        PatternsConfig {
            auto: vec![
                r"^tail -f".to_string(),
                r"^watch ".to_string(),
            ],
            interactive: vec![
                r"^npm run (dev|start|serve|watch)".to_string(),
                r"^yarn (dev|start|serve|watch)".to_string(),
                r"^pnpm (dev|start|serve|watch)".to_string(),
                r"^docker compose up".to_string(),
            ],
        }
    }
}
