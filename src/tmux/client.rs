//! Tmux client implementation

use color_eyre::eyre::{eyre, Context, Result};
use std::{
    env,
    path::PathBuf,
    process::Command,
};

use super::types::{Pane, SplitDirection, Window};

pub struct TmuxClient {
    socket_path: PathBuf,
}

impl TmuxClient {
    /// Create a new TmuxClient from the TMUX environment variable
    pub fn new() -> Result<Self> {
        let tmux_env = env::var("TMUX").context("Not running inside tmux (TMUX env not set)")?;

        // TMUX format: /path/to/socket,pid,pane
        let socket_path = tmux_env
            .split(',')
            .next()
            .ok_or_else(|| eyre!("Invalid TMUX env format"))?;

        Ok(Self {
            socket_path: PathBuf::from(socket_path),
        })
    }

    /// Check if we're running inside tmux
    pub fn is_inside_tmux() -> bool {
        env::var("TMUX").is_ok()
    }

    /// Execute a tmux command and return the output
    fn execute(&self, args: &[&str]) -> Result<String> {
        let output = Command::new("tmux")
            .arg("-S")
            .arg(&self.socket_path)
            .args(args)
            .output()
            .context("Failed to execute tmux command")?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(eyre!("tmux command failed: {}", stderr));
        }

        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    }

    /// Execute a tmux command without checking output
    fn execute_silent(&self, args: &[&str]) -> Result<()> {
        Command::new("tmux")
            .arg("-S")
            .arg(&self.socket_path)
            .args(args)
            .output()
            .context("Failed to execute tmux command")?;
        Ok(())
    }

    /// Get the current pane ID
    pub fn current_pane(&self) -> Result<String> {
        let output = self.execute(&["display-message", "-p", "#{pane_id}"])?;
        Ok(output.trim().to_string())
    }

    /// Get the current session ID
    pub fn current_session(&self) -> Result<String> {
        let output = self.execute(&["display-message", "-p", "#{session_id}"])?;
        Ok(output.trim().to_string())
    }

    /// List all panes for a specific window with their geometry
    pub fn list_panes_for_window(&self, window_index: usize) -> Result<Vec<Pane>> {
        let target = format!(":{}", window_index);
        let output = self.execute(&[
            "list-panes",
            "-t",
            &target,
            "-F",
            "#{pane_id}\t#{pane_index}\t#{pane_current_command}\t#{pane_left}\t#{pane_top}\t#{pane_width}\t#{pane_height}\t#{pane_pid}",
        ])?;

        let mut panes = Vec::new();

        for line in output.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() >= 8 {
                let tmux_command = parts[2].to_string();
                let is_idle = matches!(tmux_command.as_str(), "zsh" | "bash" | "sh" | "fish");

                // Try child process command, fall back to tmux pane_current_command
                let pid = parts[7];
                let command = self.get_child_command(pid).unwrap_or(tmux_command);

                panes.push(Pane {
                    id: parts[0].to_string(),
                    index: parts[1].parse().unwrap_or(0),
                    command,
                    is_idle,
                    left: parts[3].parse().unwrap_or(0),
                    top: parts[4].parse().unwrap_or(0),
                    width: parts[5].parse().unwrap_or(10),
                    height: parts[6].parse().unwrap_or(10),
                });
            }
        }

        Ok(panes)
    }

    /// List all panes in current session
    pub fn list_all_panes(&self) -> Result<Vec<Pane>> {
        let output = self.execute(&[
            "list-panes",
            "-a",
            "-F",
            "#{pane_id}",
        ])?;

        Ok(output.lines().map(|id| Pane {
            id: id.to_string(),
            index: 0,
            command: String::new(),
            is_idle: false,
            left: 0,
            top: 0,
            width: 0,
            height: 0,
        }).collect())
    }

    /// Check if a pane exists
    pub fn pane_exists(&self, pane_id: &str) -> bool {
        self.list_all_panes()
            .map(|panes| panes.iter().any(|p| p.id == pane_id))
            .unwrap_or(false)
    }

    /// Get command name from child process of shell
    fn get_child_command(&self, shell_pid: &str) -> Option<String> {
        let pgrep_output = Command::new("pgrep")
            .args(["-P", shell_pid])
            .output()
            .ok()?;

        if !pgrep_output.status.success() {
            return None;
        }

        let children = String::from_utf8_lossy(&pgrep_output.stdout);
        let child_pid = children.lines().next()?.trim();

        let ps_output = Command::new("ps")
            .args(["-o", "args=", "-p", child_pid])
            .output()
            .ok()?;

        if !ps_output.status.success() {
            return None;
        }

        let full_cmd = String::from_utf8_lossy(&ps_output.stdout).trim().to_string();
        if full_cmd.is_empty() {
            return None;
        }

        let cmd = full_cmd.split_whitespace().next()?;
        let cmd_name = cmd.rsplit('/').next().unwrap_or(cmd);
        Some(cmd_name.to_string())
    }

    /// List all windows in the current session
    pub fn list_windows(&self) -> Result<Vec<Window>> {
        let output = self.execute(&[
            "list-windows",
            "-F",
            "#{window_index}\t#{window_name}\t#{window_active}",
        ])?;

        let mut windows = Vec::new();

        for line in output.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() >= 3 {
                windows.push(Window {
                    index: parts[0].parse().unwrap_or(0),
                    name: parts[1].to_string(),
                    is_active: parts[2] == "1",
                });
            }
        }

        Ok(windows)
    }

    /// Send keys to a specific pane
    pub fn send_keys(&self, pane_id: &str, keys: &str) -> Result<()> {
        self.execute(&["send-keys", "-t", pane_id, keys, "Enter"])?;
        Ok(())
    }

    /// Create a new pane by splitting
    pub fn split_window(&self, target_pane: &str, direction: SplitDirection) -> Result<String> {
        let output = self.execute(&[
            "split-window",
            direction.to_tmux_arg(),
            "-t",
            target_pane,
            "-P",
            "-F",
            "#{pane_id}",
        ])?;

        Ok(output.trim().to_string())
    }

    /// Create a new pane running a specific command
    pub fn split_window_with_command(
        &self,
        target_pane: &str,
        direction: SplitDirection,
        command: &str,
    ) -> Result<String> {
        let output = self.execute(&[
            "split-window",
            direction.to_tmux_arg(),
            "-t",
            target_pane,
            "-P",
            "-F",
            "#{pane_id}",
            command,
        ])?;

        Ok(output.trim().to_string())
    }

    /// Select (focus) a pane
    pub fn select_pane(&self, pane_id: &str) -> Result<()> {
        self.execute(&["select-pane", "-t", pane_id])?;
        Ok(())
    }

    /// Set a tmux environment variable
    pub fn set_environment(&self, name: &str, value: &str) -> Result<()> {
        self.execute(&["set-environment", "-g", name, value])?;
        Ok(())
    }

    /// Unset a tmux environment variable
    pub fn unset_environment(&self, name: &str) -> Result<()> {
        self.execute_silent(&["set-environment", "-gu", name])?;
        Ok(())
    }

    /// Get a tmux environment variable
    pub fn get_environment(&self, name: &str) -> Result<Option<String>> {
        let output = self.execute(&["show-environment", "-g", name]);
        match output {
            Ok(s) => {
                // Format is "NAME=value"
                let value = s.trim().split('=').nth(1).map(|v| v.to_string());
                Ok(value)
            }
            Err(_) => Ok(None),
        }
    }

    /// Bind a key to a command (prefix table, output suppressed)
    pub fn bind_key(&self, key: &str, command: &str) -> Result<()> {
        // Suppress output and errors with >/dev/null 2>&1
        let silent_cmd = format!("{} >/dev/null 2>&1 || true", command);
        self.execute(&["bind-key", key, "run-shell", &silent_cmd])?;
        Ok(())
    }

    /// Bind a key to a command (root table - no prefix needed)
    pub fn bind_key_root(&self, key: &str, command: &str) -> Result<()> {
        self.execute(&["bind-key", "-n", key, "run-shell", command])?;
        Ok(())
    }

    /// Unbind a key from root table
    pub fn unbind_key_root(&self, key: &str) -> Result<()> {
        self.execute_silent(&["unbind-key", "-n", key])?;
        Ok(())
    }

    /// Wait for a channel to be signaled (blocking)
    pub fn wait_for(&self, channel: &str) -> Result<()> {
        self.execute(&["wait-for", channel])?;
        Ok(())
    }

    /// Signal a wait-for channel
    pub fn signal_wait(&self, channel: &str) -> Result<()> {
        self.execute(&["wait-for", "-S", channel])?;
        Ok(())
    }

    /// Display a popup
    pub fn popup(&self, width: usize, height: usize, command: &str) -> Result<()> {
        let w = format!("{}", width);
        let h = format!("{}", height);
        self.execute(&["popup", "-E", "-w", &w, "-h", &h, command])?;
        Ok(())
    }
}
