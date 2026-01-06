//! Buffer operation tools.
//!
//! Provides MCP tools for buffer-related operations:
//! - Get current buffer info
//! - (Future: list buffers, get buffer by id, etc.)

use rmcp::{
    ErrorData as McpError,
    model::{CallToolResult, Content},
    tool, tool_router,
};

use crate::mcp::NvimMcpServer;

// ============================================================================
// Tools
// ============================================================================

#[tool_router(router = buffer_tools, vis = "pub(crate)")]
impl NvimMcpServer {
    #[tool(description = "Get information about the current buffer (file path, content)")]
    pub async fn nvim_get_current_buffer(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("Getting current buffer info");
        let result = self
            .nvim()
            .get_current_buffer()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok(CallToolResult::success(vec![Content::text(result)]))
    }
}
