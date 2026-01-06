//! Neovim client management tools.
//!
//! Provides MCP tools for managing the nvim connection:
//! - Status: Check connection status
//! - Swap: Switch to a different nvim instance

use rmcp::{
    ErrorData as McpError,
    handler::server::wrapper::Parameters,
    model::{CallToolResult, Content},
    tool, tool_router,
};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;

use crate::mcp::NvimMcpServer;

// ============================================================================
// Parameters
// ============================================================================

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SwapParams {
    /// Path to the nvim socket (e.g., "/path/to/project/.nvim/nvim.sock")
    pub socket_path: String,
}

// ============================================================================
// Tools
// ============================================================================

#[tool_router(router = client_tools, vis = "pub(crate)")]
impl NvimMcpServer {
    /// Get the current nvim connection status.
    #[tool(description = "Get the current nvim connection status (socket path, connected state)")]
    pub async fn nvim_status(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("Getting nvim connection status");

        let status = self.nvim().status();
        let result = serde_json::json!({
            "socket_path": status.socket_path,
            "connected": status.connected,
        });

        Ok(CallToolResult::success(vec![Content::text(
            serde_json::to_string_pretty(&result).unwrap_or_else(|_| format!("{:?}", result)),
        )]))
    }

    /// Swap to a different nvim instance by specifying a new socket path.
    #[tool(description = "Swap to a different nvim instance by specifying a new socket path. Disconnects from current instance.")]
    pub async fn nvim_swap(
        &self,
        Parameters(params): Parameters<SwapParams>,
    ) -> Result<CallToolResult, McpError> {
        tracing::debug!(socket_path = %params.socket_path, "Swapping nvim connection");

        match self.nvim().swap(&params.socket_path) {
            Ok(()) => {
                let result = serde_json::json!({
                    "success": true,
                    "socket_path": params.socket_path,
                    "message": "Swapped to new nvim instance"
                });
                Ok(CallToolResult::success(vec![Content::text(
                    serde_json::to_string_pretty(&result).unwrap_or_else(|_| format!("{:?}", result)),
                )]))
            }
            Err(e) => {
                let result = serde_json::json!({
                    "success": false,
                    "socket_path": params.socket_path,
                    "error": e.to_string()
                });
                Ok(CallToolResult::success(vec![Content::text(
                    serde_json::to_string_pretty(&result).unwrap_or_else(|_| format!("{:?}", result)),
                )]))
            }
        }
    }

    /// List available nvim sockets in common locations.
    #[tool(description = "List available nvim sockets in common locations (current dir, /tmp, etc.)")]
    pub async fn nvim_list_sockets(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("Listing available nvim sockets");

        // Check common locations for nvim sockets
        let lua_code = r#"
            local sockets = {}
            local cwd = vim.fn.getcwd()

            -- Helper to check if file exists and is a socket
            local function check_socket(path)
                local stat = vim.loop.fs_stat(path)
                return stat and stat.type == "socket"
            end

            -- Check .nvim/nvim.sock in cwd
            local cwd_socket = cwd .. "/.nvim/nvim.sock"
            if check_socket(cwd_socket) then
                table.insert(sockets, { path = cwd_socket, location = "cwd" })
            end

            -- Check /tmp for nvim sockets
            local handle = vim.loop.fs_scandir("/tmp")
            if handle then
                while true do
                    local name, type = vim.loop.fs_scandir_next(handle)
                    if not name then break end
                    if type == "socket" and name:match("^nvim") then
                        table.insert(sockets, { path = "/tmp/" .. name, location = "/tmp" })
                    end
                end
            end

            -- Check XDG_RUNTIME_DIR
            local xdg_runtime = os.getenv("XDG_RUNTIME_DIR")
            if xdg_runtime then
                local xdg_handle = vim.loop.fs_scandir(xdg_runtime)
                if xdg_handle then
                    while true do
                        local name, type = vim.loop.fs_scandir_next(xdg_handle)
                        if not name then break end
                        if type == "socket" and name:match("^nvim") then
                            table.insert(sockets, { path = xdg_runtime .. "/" .. name, location = "XDG_RUNTIME_DIR" })
                        end
                    end
                end
            end

            return vim.json.encode(sockets)
        "#;

        // Try to get the list from current nvim, but if not connected, return empty
        let result = match self.nvim().execute_lua(lua_code) {
            Ok(v) => format!("{:?}", v),
            Err(_) => {
                // Not connected, try to find sockets manually
                let mut sockets = Vec::new();

                // Check cwd/.nvim/nvim.sock
                if let Ok(cwd) = std::env::current_dir() {
                    let cwd_socket = cwd.join(".nvim/nvim.sock");
                    if cwd_socket.exists() {
                        sockets.push(serde_json::json!({
                            "path": cwd_socket.to_string_lossy(),
                            "location": "cwd"
                        }));
                    }
                }

                // Check /tmp for nvim sockets
                if let Ok(entries) = std::fs::read_dir("/tmp") {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                            if name.starts_with("nvim") {
                                sockets.push(serde_json::json!({
                                    "path": path.to_string_lossy(),
                                    "location": "/tmp"
                                }));
                            }
                        }
                    }
                }

                serde_json::to_string_pretty(&sockets).unwrap_or_else(|_| "[]".to_string())
            }
        };

        Ok(CallToolResult::success(vec![Content::text(result)]))
    }
}
