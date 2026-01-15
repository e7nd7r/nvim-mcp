//! Unix socket server for receiving IPC messages

use std::os::unix::net::UnixListener;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::fs;

use color_eyre::eyre::{Context, Result};

use super::protocol::{Message, Response};

pub struct Server {
    listener: UnixListener,
    socket_path: std::path::PathBuf,
}

impl Server {
    /// Create a new server at the given socket path
    pub fn new(socket_path: &Path) -> Result<Self> {
        // Remove existing socket if present
        if socket_path.exists() {
            fs::remove_file(socket_path)?;
        }

        // Ensure parent directory exists
        if let Some(parent) = socket_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let listener = UnixListener::bind(socket_path)
            .context("Failed to bind Unix socket")?;

        Ok(Self {
            listener,
            socket_path: socket_path.to_path_buf(),
        })
    }

    /// Wait for a single message and return it
    pub fn wait_for_message(&self) -> Result<Message> {
        let (stream, _) = self.listener.accept()
            .context("Failed to accept connection")?;

        let mut reader = BufReader::new(&stream);
        let mut line = String::new();
        reader.read_line(&mut line)
            .context("Failed to read message")?;

        let message: Message = serde_json::from_str(line.trim())
            .context("Failed to parse message")?;

        // Send acknowledgment
        let mut stream = stream;
        let response = serde_json::to_string(&Response::Ok)?;
        writeln!(stream, "{}", response)?;

        Ok(message)
    }

    /// Get the socket path
    pub fn socket_path(&self) -> &Path {
        &self.socket_path
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // Clean up socket file
        let _ = fs::remove_file(&self.socket_path);
    }
}
