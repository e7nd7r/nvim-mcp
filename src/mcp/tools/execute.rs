//! Code execution tools.
//!
//! Provides MCP tools for executing code in Neovim:
//! - Lua code execution
//! - Vim command execution
//! - Vimscript expression evaluation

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
pub struct ExecuteLuaParams {
    /// Lua code to execute in Neovim
    pub code: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CommandParams {
    /// Vim command to execute (without the leading :)
    pub command: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EvalParams {
    /// Vimscript expression to evaluate
    pub expr: String,
}

// ============================================================================
// Tools
// ============================================================================

#[tool_router(router = execute_tools, vis = "pub(crate)")]
impl NvimMcpServer {
    #[tool(description = "Execute Lua code in Neovim and return the result")]
    pub async fn nvim_execute_lua(
        &self,
        Parameters(params): Parameters<ExecuteLuaParams>,
    ) -> Result<CallToolResult, McpError> {
        tracing::debug!(code = %params.code, "Executing Lua code");
        let result = self
            .nvim()
            .execute_lua(&params.code)
            .map(|v| format!("{:?}", v))
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![Content::text(result)]))
    }

    #[tool(description = "Execute a Vim command in Neovim (like :command)")]
    pub async fn nvim_command(
        &self,
        Parameters(params): Parameters<CommandParams>,
    ) -> Result<CallToolResult, McpError> {
        tracing::debug!(command = %params.command, "Executing Vim command");
        let result = self
            .nvim()
            .command(&params.command)
            .map(|()| format!("Command executed: {}", params.command))
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![Content::text(result)]))
    }

    #[tool(description = "Evaluate a Vimscript expression and return the result")]
    pub async fn nvim_eval(
        &self,
        Parameters(params): Parameters<EvalParams>,
    ) -> Result<CallToolResult, McpError> {
        tracing::debug!(expr = %params.expr, "Evaluating Vimscript expression");
        let result = self
            .nvim()
            .eval(&params.expr)
            .map(|v| format!("{:?}", v))
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![Content::text(result)]))
    }
}
