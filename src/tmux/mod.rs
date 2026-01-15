//! Tmux client using Unix socket communication
//!
//! Tmux uses a control protocol over Unix sockets. The socket path is in the TMUX
//! environment variable in the format: `/path/to/socket,server_pid,pane_id`

mod client;
mod types;

pub use client::TmuxClient;
pub use types::{Pane, Window, SplitDirection};
