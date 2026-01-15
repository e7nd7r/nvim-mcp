//! Unix socket client for sending IPC messages

use std::os::unix::net::UnixStream;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;

use color_eyre::eyre::{Context, Result};

use super::protocol::{Message, Response};

pub struct Client;

impl Client {
    /// Send a message to the server and wait for response
    pub fn send(socket_path: &Path, message: Message) -> Result<Response> {
        let mut stream = UnixStream::connect(socket_path)
            .context("Failed to connect to socket")?;

        // Send message
        let msg = serde_json::to_string(&message)?;
        writeln!(stream, "{}", msg)?;

        // Read response
        let mut reader = BufReader::new(&stream);
        let mut line = String::new();
        reader.read_line(&mut line)
            .context("Failed to read response")?;

        let response: Response = serde_json::from_str(line.trim())
            .context("Failed to parse response")?;

        Ok(response)
    }

    /// Send approve message
    pub fn approve(socket_path: &Path) -> Result<Response> {
        Self::send(socket_path, Message::Approve)
    }

    /// Send deny message
    pub fn deny(socket_path: &Path) -> Result<Response> {
        Self::send(socket_path, Message::Deny)
    }

    /// Ping the server
    pub fn ping(socket_path: &Path) -> Result<bool> {
        match Self::send(socket_path, Message::Ping) {
            Ok(Response::Pong) => Ok(true),
            Ok(_) => Ok(false),
            Err(_) => Ok(false),
        }
    }
}
