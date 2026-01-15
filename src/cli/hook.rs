//! Hook handler - Claude Code PreToolUse hook

use color_eyre::eyre::Result;
use regex::Regex;
use serde::Deserialize;
use std::io::{self, BufRead, Read, Write};
use std::os::unix::net::UnixListener;

use super::shell_parser::extract_commands;
use super::App;
use crate::ipc::{self, HookResponse};
use crate::tmux::{TmuxClient, SplitDirection};

/// Input from Claude Code PreToolUse hook
#[derive(Debug, Deserialize)]
struct HookInput {
    tool_name: Option<String>,
    tool_input: Option<ToolInput>,
}

#[derive(Debug, Deserialize)]
struct ToolInput {
    command: Option<String>,
}

/// Result of pattern matching
#[derive(Debug, PartialEq)]
enum MatchResult {
    Auto,
    Interactive,
    None,
}

const EXEC_PANE_ENV: &str = "CLAUDE_EXEC_PANE";

impl App {
    /// Run the hook - reads from stdin, processes, writes to stdout/stderr
    pub fn run_hook(&self) -> Result<()> {
        // Read input from stdin
        let mut input = String::new();
        io::stdin().read_to_string(&mut input)?;

        // Parse the hook input
        let hook_input: HookInput = serde_json::from_str(&input)
            .unwrap_or(HookInput { tool_name: None, tool_input: None });

        // Only handle Bash tool
        let tool_name = hook_input.tool_name.as_deref().unwrap_or("");
        if tool_name != "Bash" {
            return self.output_allow();
        }

        // Get the command
        let command = hook_input
            .tool_input
            .and_then(|t| t.command)
            .unwrap_or_default();

        if command.is_empty() {
            return self.output_allow();
        }

        // Must be inside tmux
        if !TmuxClient::is_inside_tmux() {
            return self.output_allow();
        }

        // Match against patterns
        match self.match_command(&command) {
            MatchResult::Auto => self.handle_auto(&command),
            MatchResult::Interactive => self.handle_interactive(&command),
            MatchResult::None => self.output_allow(),
        }
    }

    /// Match command against configured patterns
    /// Uses shell parser to extract actual command names (not arguments)
    fn match_command(&self, command: &str) -> MatchResult {
        // Extract command names from the shell string
        // e.g., "git commit -m 'pass'" -> ["git commit"]
        // e.g., "echo hi && pass show" -> ["echo hi", "pass show"]
        let commands = extract_commands(command);

        // Check AUTO patterns against each extracted command
        for pattern in &self.config.patterns.auto {
            if let Ok(re) = Regex::new(pattern) {
                for cmd in &commands {
                    if re.is_match(cmd) {
                        return MatchResult::Auto;
                    }
                }
            }
        }

        // Check INTERACTIVE patterns against each extracted command
        for pattern in &self.config.patterns.interactive {
            if let Ok(re) = Regex::new(pattern) {
                for cmd in &commands {
                    if re.is_match(cmd) {
                        return MatchResult::Interactive;
                    }
                }
            }
        }

        MatchResult::None
    }

    /// Handle AUTO pattern - send to tmux pane with wait-approve and wait for response
    fn handle_auto(&self, command: &str) -> Result<()> {
        let tmux = TmuxClient::new()?;

        // Get or create execution pane
        let exec_pane = self.get_or_create_exec_pane(&tmux)?;

        // Create IPC socket for wait-approve to respond to
        let hook_socket = ipc::hook_socket_path();
        if hook_socket.exists() {
            std::fs::remove_file(&hook_socket)?;
        }
        let listener = UnixListener::bind(&hook_socket)?;

        // Build command with pipe to wait-approve
        let bin = std::env::current_exe()?.display().to_string();
        let escaped_cmd = command.replace("'", "'\\''");
        let hook_socket_str = hook_socket.display();
        let full_cmd = format!(
            "{} 2>&1 | {} wait-approve --command '{}' --hook-socket '{}'",
            command, bin, escaped_cmd, hook_socket_str
        );

        // Send command to exec pane
        tmux.send_keys(&exec_pane, &full_cmd)?;

        // Wait for response from wait-approve
        let (stream, _) = listener.accept()?;
        let mut reader = std::io::BufReader::new(&stream);
        let mut line = String::new();
        reader.read_line(&mut line)?;

        // Clean up socket
        let _ = std::fs::remove_file(&hook_socket);

        // Parse response
        let response: HookResponse = serde_json::from_str(line.trim())?;

        match response {
            HookResponse::Approved { output } => {
                // Exit 2 to prevent Claude from running command again,
                // but provide the output on stderr so Claude sees it
                eprintln!("{}", output);
                std::process::exit(2);
            }
            HookResponse::Denied => {
                self.output_block(&format!(
                    "[nvim-mcp] User denied command '{}'",
                    command
                ))
            }
        }
    }

    /// Handle INTERACTIVE pattern - show picker
    fn handle_interactive(&self, command: &str) -> Result<()> {
        // TODO: Port picker UI
        eprintln!(
            "[nvim-mcp] Interactive command '{}' - picker not yet implemented",
            command
        );
        std::process::exit(2);
    }

    /// Get or create execution pane for running commands
    fn get_or_create_exec_pane(&self, tmux: &TmuxClient) -> Result<String> {
        let current_session = tmux.current_session()?;

        // Check for existing exec pane
        if let Some(stored) = tmux.get_environment(EXEC_PANE_ENV)? {
            let parts: Vec<&str> = stored.split(':').collect();
            if parts.len() == 2 {
                let pane_id = parts[0];
                let session_id = parts[1];

                if session_id == current_session && tmux.pane_exists(pane_id) {
                    return Ok(pane_id.to_string());
                }
            }
        }

        // Create new exec pane
        let claude_pane = tmux.current_pane()?;
        let new_pane = tmux.split_window(&claude_pane, SplitDirection::Down)?;

        // Store the pane ID
        tmux.set_environment(EXEC_PANE_ENV, &format!("{}:{}", new_pane, current_session))?;

        // Return focus to Claude pane
        tmux.select_pane(&claude_pane)?;

        Ok(new_pane)
    }

    /// Output allow response (empty JSON)
    fn output_allow(&self) -> Result<()> {
        println!("{{}}");
        Ok(())
    }

    /// Output block response (stderr message + exit 2)
    fn output_block(&self, message: &str) -> Result<()> {
        eprintln!("{}", message);
        std::process::exit(2);
    }
}
