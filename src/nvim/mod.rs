//! Neovim client module.
//!
//! Provides msgpack-rpc communication with Neovim over Unix sockets.

mod client;

pub use client::{ConnectionStatus, NvimClient, SharedNvimClient};
