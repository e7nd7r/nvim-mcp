//! Neovim MCP Server
//!
//! An MCP server that exposes Neovim functionality as tools.
//! Connects to Neovim via msgpack-rpc over Unix socket.
//!
//! ## Architecture
//!
//! - `nvim`: Neovim RPC client with auto-reconnect
//! - `mcp`: MCP server implementation using rmcp

pub mod mcp;
pub mod nvim;

pub use mcp::NvimMcpServer;
pub use nvim::SharedNvimClient;
