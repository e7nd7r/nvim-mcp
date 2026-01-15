//! CLI definition for nvim-mcp
//!
//! Subcommands:
//! - mcp: Run the MCP server
//! - hook: Claude Code PreToolUse hook (sensitive-guard)
//! - execute: Run command with output capture and approval
//! - send: Send IPC message (used by keybindings)

mod app;
mod execute;
mod hook;
mod mcp;
mod send;
mod shell_parser;
mod wait_approve;

pub use app::App;

use std::path::PathBuf;
use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(name = "nvim-mcp")]
#[command(about = "MCP server for Neovim and Claude tmux hook")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Run the MCP server (stdio transport)
    Mcp,

    /// Claude Code PreToolUse hook (sensitive-guard)
    ///
    /// Reads tool invocation JSON from stdin, checks patterns:
    /// - AUTO patterns: executes with output capture and approval
    /// - INTERACTIVE patterns: shows picker UI to choose/create pane
    Hook,

    /// Execute a command with output capture and approval
    ///
    /// Runs the command, captures output to a viewer pane,
    /// and waits for user approval via IPC socket.
    Execute {
        /// The command to execute
        #[arg(required = true)]
        command: Vec<String>,
    },

    /// Send an IPC message (used by keybindings)
    Send {
        /// Socket path (optional, auto-detected if not provided)
        #[arg(long)]
        socket: Option<PathBuf>,

        /// Message to send
        #[arg(value_enum)]
        message: SendMessage,
    },

    /// Wait for approval after command execution
    ///
    /// Reads command output from stdin, displays it, then waits for
    /// approval via IPC (keybinding) or typed input (yes/no).
    /// Used as: <command> | nvim-mcp wait-approve
    WaitApprove {
        /// The original command (for display)
        #[arg(long)]
        command: Option<String>,

        /// Socket path to send response back to hook
        #[arg(long)]
        hook_socket: Option<PathBuf>,
    },
}

#[derive(Debug, Clone, ValueEnum)]
pub enum SendMessage {
    /// Approve the pending action
    Approve,
    /// Deny the pending action
    Deny,
    /// Ping the server
    Ping,
}
