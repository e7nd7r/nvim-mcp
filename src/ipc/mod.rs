//! IPC module - Unix socket communication
//!
//! Provides a general-purpose Unix socket for inter-process communication.
//! Socket location:
//! - Project with .nvim/: .nvim/nvim-mcp.sock
//! - Otherwise: /tmp/nvim-mcp.sock
//!
//! Used for:
//! - Approval/denial responses from keybindings
//! - Future extensibility (command routing, status queries, etc.)

mod server;
mod client;
mod protocol;

pub use server::Server;
pub use client::Client;
pub use protocol::{Message, Response, HookResponse};

use std::path::PathBuf;

/// Get socket path - project .nvim/ if exists, otherwise /tmp
pub fn socket_path() -> PathBuf {
    if let Some(nvim_dir) = find_nvim_dir() {
        nvim_dir.join("nvim-mcp.sock")
    } else {
        PathBuf::from("/tmp/nvim-mcp.sock")
    }
}

/// Get a unique socket path for hook communication (based on PID)
pub fn hook_socket_path() -> PathBuf {
    let pid = std::process::id();
    PathBuf::from(format!("/tmp/nvim-mcp-hook-{}.sock", pid))
}

/// Search up from cwd to find .nvim directory
fn find_nvim_dir() -> Option<PathBuf> {
    let mut dir = std::env::current_dir().ok()?;

    loop {
        let nvim_dir = dir.join(".nvim");
        if nvim_dir.is_dir() {
            return Some(nvim_dir);
        }
        if !dir.pop() {
            break;
        }
    }

    None
}
