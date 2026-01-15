//! Send handler - IPC message sender

use color_eyre::eyre::Result;
use std::path::PathBuf;

use super::{App, SendMessage};
use crate::ipc::{self, Client, Message};

impl App {
    /// Send an IPC message to the socket
    pub fn run_send(&self, socket: Option<PathBuf>, message: SendMessage) -> Result<()> {
        let socket_path = socket.unwrap_or_else(ipc::socket_path);

        let msg = match message {
            SendMessage::Approve => Message::Approve,
            SendMessage::Deny => Message::Deny,
            SendMessage::Ping => Message::Ping,
        };

        Client::send(&socket_path, msg)?;
        Ok(())
    }
}
