//! Explainer tools for replayable code explanations.
//!
//! Provides MCP tools for creating and playing back code explanations:
//! - List available explanations
//! - Create new explanations
//! - Get explanation details
//! - Play/control explanation playback

use rmcp::{
    handler::server::wrapper::Parameters,
    model::CallToolResult,
    schemars::{self, JsonSchema},
    tool, tool_router, ErrorData as McpError,
};
use serde::{Deserialize, Serialize};

use crate::mcp::{output::nvim_result_to_content, NvimMcpServer};

// ============================================================================
// Types for Explanation Data
// ============================================================================

/// A marker pointing to a code region
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Marker {
    /// File path (relative to project root)
    pub file: String,
    /// Starting line number (1-indexed)
    pub start_line: u32,
    /// Ending line number (1-indexed)
    pub end_line: u32,
    /// Type of highlight: "primary", "secondary", or "context"
    #[serde(default = "default_highlight_type")]
    pub highlight_type: String,
}

fn default_highlight_type() -> String {
    "primary".to_string()
}

/// A single step in an explanation
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Step {
    /// Step ID (kebab-case)
    pub id: String,
    /// Step title
    pub title: String,
    /// Markdown content explaining this step. Supports full GitHub-flavored markdown
    /// including headers, lists, code blocks, and **mermaid diagrams** (```mermaid).
    pub content: String,
    /// Code markers for this step
    #[serde(default)]
    pub markers: Vec<Marker>,
}

/// Full explanation structure
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Explanation {
    /// Unique identifier (used as filename)
    pub id: String,
    /// Human-readable title
    pub title: String,
    /// Optional description
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Ordered list of steps
    pub steps: Vec<Step>,
    /// Optional tags for categorization
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

// ============================================================================
// Parameters
// ============================================================================

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CreateExplanationParams {
    /// The explanation to create (JSON object with id, title, steps, etc.)
    pub explanation: Explanation,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetExplanationParams {
    /// Explanation ID
    pub id: String,
    /// Optional step number to get (1-indexed). If not provided, returns full explanation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PlayExplanationParams {
    /// Explanation ID to play
    pub id: String,
    /// Starting step (1-indexed, defaults to 1)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct StepExplanationParams {
    /// Direction to step: "next" or "prev"
    pub direction: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeleteExplanationParams {
    /// Explanation ID to delete
    pub id: String,
}

// ============================================================================
// Tools
// ============================================================================

#[tool_router(router = explainer_tools, vis = "pub(crate)")]
impl NvimMcpServer {
    #[tool(
        description = "List all available explanations. Returns IDs, titles, and step counts."
    )]
    pub async fn explainer_list(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("Listing explanations");

        let lua_code = r#"
            local explainer = require('nvim-mcp').explainer
            local list = explainer.list()
            return vim.json.encode(list)
        "#;

        let result = self
            .nvim()
            .execute_lua(lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    #[tool(
        description = "Create and save a new explanation. Validates the structure before saving. Step content supports GitHub-flavored markdown including mermaid diagrams."
    )]
    pub async fn explainer_create(
        &self,
        Parameters(params): Parameters<CreateExplanationParams>,
    ) -> Result<CallToolResult, McpError> {
        tracing::debug!(id = %params.explanation.id, "Creating explanation");

        // Serialize the explanation to JSON for Lua
        let json = serde_json::to_string(&params.explanation).map_err(|e| {
            McpError::internal_error(format!("JSON serialization error: {}", e), None)
        })?;

        // Use [=[ ]=] long string to avoid issues with [[ ]] in JSON
        let lua_code = format!(
            r#"
            local explainer = require('nvim-mcp').explainer
            local explanation = vim.json.decode([=[{}]=])
            local success, errors = explainer.create(explanation)
            if success then
                return vim.json.encode({{ success = true, id = explanation.id }})
            else
                return vim.json.encode({{ success = false, errors = errors }})
            end
        "#,
            json
        );

        let result = self
            .nvim()
            .execute_lua(&lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    #[tool(description = "Get an explanation by ID, optionally returning only a specific step.")]
    pub async fn explainer_get(
        &self,
        Parameters(params): Parameters<GetExplanationParams>,
    ) -> Result<CallToolResult, McpError> {
        tracing::debug!(id = %params.id, step = ?params.step, "Getting explanation");

        let lua_code = if let Some(step) = params.step {
            format!(
                r#"
                local explainer = require('nvim-mcp').explainer
                local result, err = explainer.get("{}", {})
                if result then
                    return vim.json.encode(result)
                else
                    return vim.json.encode({{ error = err }})
                end
            "#,
                params.id, step
            )
        } else {
            format!(
                r#"
                local explainer = require('nvim-mcp').explainer
                local result, err = explainer.get("{}")
                if result then
                    return vim.json.encode(result)
                else
                    return vim.json.encode({{ error = err }})
                end
            "#,
                params.id
            )
        };

        let result = self
            .nvim()
            .execute_lua(&lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    #[tool(
        description = "Play an explanation, opening the UI and highlighting code. Optionally start at a specific step."
    )]
    pub async fn explainer_play(
        &self,
        Parameters(params): Parameters<PlayExplanationParams>,
    ) -> Result<CallToolResult, McpError> {
        tracing::debug!(id = %params.id, step = ?params.step, "Playing explanation");

        let lua_code = if let Some(step) = params.step {
            format!(
                r#"
                local explainer = require('nvim-mcp').explainer
                local success = explainer.play("{}", {})
                local state = explainer.state()
                return vim.json.encode({{ success = success, state = state }})
            "#,
                params.id, step
            )
        } else {
            format!(
                r#"
                local explainer = require('nvim-mcp').explainer
                local success = explainer.play("{}")
                local state = explainer.state()
                return vim.json.encode({{ success = success, state = state }})
            "#,
                params.id
            )
        };

        let result = self
            .nvim()
            .execute_lua(&lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    #[tool(description = "Navigate to next or previous step in the current explanation.")]
    pub async fn explainer_step(
        &self,
        Parameters(params): Parameters<StepExplanationParams>,
    ) -> Result<CallToolResult, McpError> {
        tracing::debug!(direction = %params.direction, "Stepping explanation");

        let lua_fn = match params.direction.as_str() {
            "next" => "next",
            "prev" => "prev",
            _ => {
                return Err(McpError::invalid_params(
                    "direction must be 'next' or 'prev'",
                    None,
                ))
            }
        };

        let lua_code = format!(
            r#"
            local explainer = require('nvim-mcp').explainer
            local success = explainer.{}()
            local state = explainer.state()
            return vim.json.encode({{ success = success, state = state }})
        "#,
            lua_fn
        );

        let result = self
            .nvim()
            .execute_lua(&lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    #[tool(description = "Stop the current explanation playback and close the UI.")]
    pub async fn explainer_stop(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("Stopping explanation");

        let lua_code = r#"
            local explainer = require('nvim-mcp').explainer
            explainer.stop()
            return vim.json.encode({ success = true })
        "#;

        let result = self
            .nvim()
            .execute_lua(lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    #[tool(description = "Get the current explainer state (active, id, step, total).")]
    pub async fn explainer_state(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("Getting explainer state");

        let lua_code = r#"
            local explainer = require('nvim-mcp').explainer
            local state = explainer.state()
            return vim.json.encode(state)
        "#;

        let result = self
            .nvim()
            .execute_lua(lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    #[tool(description = "Delete an explanation by ID.")]
    pub async fn explainer_delete(
        &self,
        Parameters(params): Parameters<DeleteExplanationParams>,
    ) -> Result<CallToolResult, McpError> {
        tracing::debug!(id = %params.id, "Deleting explanation");

        let lua_code = format!(
            r#"
            local explainer = require('nvim-mcp').explainer
            local success, err = explainer.delete("{}")
            if success then
                return vim.json.encode({{ success = true }})
            else
                return vim.json.encode({{ success = false, error = err }})
            end
        "#,
            params.id
        );

        let result = self
            .nvim()
            .execute_lua(&lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }
}
