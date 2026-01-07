//! Tool handlers for the Neovim MCP server.
//!
//! Handlers are grouped by functionality:
//! - `execute`: Code execution (Lua, Vimscript, commands)
//! - `buffer`: Buffer operations (get current, list, etc.)
//! - `dap`: Debug Adapter Protocol (breakpoints, stepping, inspection)
//! - `client`: Connection management (status, swap instances)
//! - `explainer`: Replayable code explanations

pub mod buffer;
pub mod client;
pub mod dap;
pub mod execute;
pub mod explainer;
