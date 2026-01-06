//! MCP server implementation for Neovim.

use rmcp::{
    handler::server::{ServerHandler, router::tool::ToolRouter},
    model::{Implementation, ProtocolVersion, ServerCapabilities, ServerInfo},
    tool_handler,
};
use std::sync::Arc;

use crate::nvim::SharedNvimClient;

// ============================================================================
// State
// ============================================================================

/// Application state shared across all tool handlers.
#[derive(Clone)]
pub struct AppState {
    pub nvim: SharedNvimClient,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            nvim: SharedNvimClient::with_default_path(),
        }
    }
}

// ============================================================================
// MCP Server
// ============================================================================

/// Neovim MCP Server
#[derive(Clone)]
pub struct NvimMcpServer {
    state: Arc<AppState>,
    tool_router: ToolRouter<NvimMcpServer>,
}

impl NvimMcpServer {
    pub fn new() -> Self {
        tracing::info!("Initializing Neovim MCP server");
        let state = Arc::new(AppState::new());
        tracing::info!("Neovim MCP server initialized");

        Self {
            state,
            tool_router: Self::tool_router(),
        }
    }

    /// Get the Neovim client.
    pub fn nvim(&self) -> &SharedNvimClient {
        &self.state.nvim
    }

    /// Build the combined tool router from all tool modules.
    fn tool_router() -> ToolRouter<Self> {
        Self::execute_tools() + Self::buffer_tools() + Self::dap_tools() + Self::client_tools()
    }
}

#[tool_handler]
impl ServerHandler for NvimMcpServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            protocol_version: ProtocolVersion::V_2024_11_05,
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            server_info: Implementation::from_build_env(),
            instructions: Some(
                r#"Neovim MCP Server - Control Neovim from AI assistants.

## Core Tools

- **nvim_execute_lua**: Execute Lua code in Neovim
- **nvim_command**: Execute Vim commands (like :write, :quit)
- **nvim_eval**: Evaluate Vimscript expressions
- **nvim_get_current_buffer**: Get current buffer info (path, content)

## Debug (DAP) Tools

### Breakpoints
- **dap_add_breakpoint**: Add breakpoint at file:line (supports conditions, logpoints)
- **dap_remove_breakpoint**: Remove breakpoint at file:line
- **dap_list_breakpoints**: List all breakpoints
- **dap_clear_breakpoints**: Clear all breakpoints

### Debug Control
- **dap_continue**: Start/continue debugging
- **dap_step_over**: Step over current line
- **dap_step_into**: Step into function
- **dap_step_out**: Step out of function
- **dap_terminate**: Stop debugging
- **dap_restart**: Restart debug session
- **dap_run_to_cursor**: Run to cursor position

### Inspection
- **dap_status**: Get debug session status
- **dap_stack_trace**: Get current stack trace
- **dap_scopes**: Get local variables
- **dap_eval**: Evaluate expression in debug context
- **dap_repl_open**: Open DAP REPL
- **dap_list_configs**: List available debug configurations

## Connection

The server auto-reconnects to Neovim on each tool call.
Neovim must be running with the nvim-mcp plugin (creates socket at .nvim/nvim.sock).
"#
                .to_string(),
            ),
        }
    }
}
