//! MCP server module for Neovim integration.
//!
//! Provides an MCP server that exposes Neovim commands as tools.
//! Tools are organized by functionality in submodules.

mod output;
mod server;
mod tools;

pub use output::nvim_result_to_content;
pub use server::NvimMcpServer;
