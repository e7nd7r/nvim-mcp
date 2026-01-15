//! IPC protocol definitions

use serde::{Deserialize, Serialize};

/// Messages that can be sent to the server
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Message {
    /// User approved the action
    Approve,
    /// User denied the action
    Deny,
    /// Ping to check if server is alive
    Ping,
}

/// Messages from wait-approve back to hook (includes output)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum HookResponse {
    /// User approved - includes command output
    Approved { output: String },
    /// User denied
    Denied,
}

/// Server responses
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum Response {
    /// Acknowledgment
    Ok,
    /// Error with message
    Error(String),
    /// Pong response to ping
    Pong,
}
