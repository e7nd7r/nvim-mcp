//! nvim-mcp - MCP server and Claude tmux hook
//!
//! Subcommands:
//! - mcp: Run the MCP server (stdio transport)
//! - hook: Claude Code PreToolUse hook
//! - execute: Run command with approval
//! - send: Send IPC message

use clap::Parser;
use color_eyre::eyre::Result;

mod cli;
mod config;
mod ipc;
mod tmux;

use cli::{App, Cli, Commands, SendMessage};

#[tokio::main]
async fn main() -> Result<()> {
    color_eyre::install()?;

    let cli = Cli::parse();
    let app = App::new()?;

    match cli.command {
        Commands::Mcp => app.run_mcp().await,
        Commands::Hook => app.run_hook(),
        Commands::Execute { command } => app.run_execute(&command.join(" ")),
        Commands::Send { socket, message } => app.run_send(socket, message),
        Commands::WaitApprove { command, hook_socket } => app.run_wait_approve(command, hook_socket).await,
    }
}
