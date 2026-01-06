//! Debug Adapter Protocol (DAP) tools.
//!
//! Provides MCP tools for debugging via nvim-dap:
//! - Breakpoint management (add, remove, list, clear)
//! - Debug control (run, step, stop)
//! - Inspection (variables, stack frames, evaluation)

use rmcp::{
    ErrorData as McpError,
    handler::server::wrapper::Parameters,
    model::CallToolResult,
    tool, tool_router,
};
use rmcp::schemars::{self, JsonSchema};
use serde::Deserialize;

use crate::mcp::{nvim_result_to_content, NvimMcpServer};

// ============================================================================
// Parameters
// ============================================================================

#[derive(Debug, Deserialize, JsonSchema)]
pub struct BreakpointParams {
    /// File path (absolute or relative to cwd)
    pub file: String,
    /// Line number (1-indexed)
    pub line: u32,
    /// Optional condition for conditional breakpoint
    #[serde(default)]
    pub condition: Option<String>,
    /// Optional log message (logpoint)
    #[serde(default)]
    pub log_message: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RemoveBreakpointParams {
    /// File path
    pub file: String,
    /// Line number (1-indexed)
    pub line: u32,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EvalParams {
    /// Expression to evaluate in current debug context
    pub expression: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct LaunchParams {
    /// Optional DAP configuration name to use
    #[serde(default)]
    pub config_name: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct RunConfigParams {
    /// Configuration index (1-indexed, from dap_list_configs)
    pub index: u32,
}

// ============================================================================
// Tools
// ============================================================================

#[tool_router(router = dap_tools, vis = "pub(crate)")]
impl NvimMcpServer {
    // ========================================================================
    // Breakpoints
    // ========================================================================

    /// Add a breakpoint at a specific file and line.
    #[tool(description = "Add a breakpoint at a specific file and line. Supports conditional breakpoints and logpoints.")]
    pub async fn dap_add_breakpoint(
        &self,
        Parameters(params): Parameters<BreakpointParams>,
    ) -> Result<CallToolResult, McpError> {
        tracing::debug!(file = %params.file, line = %params.line, "Adding breakpoint");

        let condition = params.condition.as_deref().unwrap_or("");
        let log_message = params.log_message.as_deref().unwrap_or("");

        let lua_code = format!(
            r#"
            local file = "{}"
            local line = {}
            local condition = "{}"
            local log_message = "{}"

            -- Open file if not already open
            local bufnr = vim.fn.bufadd(file)
            vim.fn.bufload(bufnr)

            -- Set breakpoint with optional condition/log
            local opts = {{}}
            if condition ~= "" then opts.condition = condition end
            if log_message ~= "" then opts.log_message = log_message end

            require('dap').set_breakpoint(
                opts.condition,
                nil,
                opts.log_message
            )

            -- We need to be in the right buffer to set breakpoint at specific line
            -- So we use the lower-level API
            local breakpoints = require('dap.breakpoints')
            breakpoints.set(opts, bufnr, line)

            return vim.json.encode({{
                success = true,
                file = file,
                line = line,
                condition = condition ~= "" and condition or nil,
                log_message = log_message ~= "" and log_message or nil
            }})
            "#,
            params.file.replace('\\', "\\\\").replace('"', "\\\""),
            params.line,
            condition.replace('\\', "\\\\").replace('"', "\\\""),
            log_message.replace('\\', "\\\\").replace('"', "\\\""),
        );

        let result = self
            .nvim()
            .execute_lua(&lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    /// Remove a breakpoint at a specific file and line.
    #[tool(description = "Remove a breakpoint at a specific file and line")]
    pub async fn dap_remove_breakpoint(
        &self,
        Parameters(params): Parameters<RemoveBreakpointParams>,
    ) -> Result<CallToolResult, McpError> {
        tracing::debug!(file = %params.file, line = %params.line, "Removing breakpoint");

        let lua_code = format!(
            r#"
            local file = "{}"
            local line = {}

            local bufnr = vim.fn.bufnr(file)
            if bufnr == -1 then
                return vim.json.encode({{ success = false, error = "File not loaded" }})
            end

            local breakpoints = require('dap.breakpoints')
            local bps = breakpoints.get(bufnr)

            if bps[line] then
                breakpoints.remove(bufnr, line)
                return vim.json.encode({{ success = true, file = file, line = line }})
            else
                return vim.json.encode({{ success = false, error = "No breakpoint at line" }})
            end
            "#,
            params.file.replace('\\', "\\\\").replace('"', "\\\""),
            params.line,
        );

        let result = self
            .nvim()
            .execute_lua(&lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    /// List all breakpoints across all files.
    #[tool(description = "List all breakpoints across all files")]
    pub async fn dap_list_breakpoints(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("Listing all breakpoints");

        let lua_code = r#"
            local breakpoints = require('dap.breakpoints')
            local all_bps = breakpoints.get()
            local result = {}

            for bufnr, buf_bps in pairs(all_bps) do
                local file = vim.api.nvim_buf_get_name(bufnr)
                for _, bp in ipairs(buf_bps) do
                    table.insert(result, {
                        file = file,
                        line = bp.line,
                        condition = bp.condition,
                        log_message = bp.logMessage,
                        hit_condition = bp.hitCondition
                    })
                end
            end

            return vim.json.encode(result)
        "#;

        let result = self
            .nvim()
            .execute_lua(lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    /// Clear all breakpoints.
    #[tool(description = "Clear all breakpoints in all files")]
    pub async fn dap_clear_breakpoints(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("Clearing all breakpoints");

        let lua_code = r#"
            require('dap.breakpoints').clear()
            return vim.json.encode({ success = true, message = "All breakpoints cleared" })
        "#;

        let result = self
            .nvim()
            .execute_lua(lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    // ========================================================================
    // Debug Control
    // ========================================================================

    /// Start or continue debugging.
    #[tool(description = "Start debugging or continue execution if paused. Optionally specify a configuration name.")]
    pub async fn dap_continue(
        &self,
        Parameters(params): Parameters<LaunchParams>,
    ) -> Result<CallToolResult, McpError> {
        tracing::debug!("DAP continue/launch");

        let lua_code = if let Some(config_name) = params.config_name {
            format!(
                r#"
                local dap = require('dap')
                -- Find config by name
                local configs = dap.configurations[vim.bo.filetype] or {{}}
                local config = nil
                for _, c in ipairs(configs) do
                    if c.name == "{}" then
                        config = c
                        break
                    end
                end
                if config then
                    dap.run(config)
                    return vim.json.encode({{ success = true, action = "launched", config = "{}" }})
                else
                    dap.continue()
                    return vim.json.encode({{ success = true, action = "continued" }})
                end
                "#,
                config_name.replace('\\', "\\\\").replace('"', "\\\""),
                config_name.replace('\\', "\\\\").replace('"', "\\\""),
            )
        } else {
            r#"
            require('dap').continue()
            return vim.json.encode({ success = true, action = "continue" })
            "#.to_string()
        };

        let result = self
            .nvim()
            .execute_lua(&lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    /// Run a specific debug configuration by index.
    #[tool(description = "Run a specific debug configuration by index (1-indexed). Use dap_list_configs to see available configurations.")]
    pub async fn dap_run_config(
        &self,
        Parameters(params): Parameters<RunConfigParams>,
    ) -> Result<CallToolResult, McpError> {
        tracing::debug!(index = %params.index, "Running DAP config by index");

        let lua_code = format!(
            r#"
            local dap = require('dap')
            local ft = vim.bo.filetype
            local configs = dap.configurations[ft] or {{}}
            local index = {}

            if index < 1 or index > #configs then
                return vim.json.encode({{
                    success = false,
                    error = "Invalid index: " .. index .. ". Available: 1-" .. #configs
                }})
            end

            local config = configs[index]
            dap.run(config)
            return vim.json.encode({{
                success = true,
                action = "launched",
                config_name = config.name,
                config_index = index
            }})
            "#,
            params.index
        );

        let result = self
            .nvim()
            .execute_lua(&lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    /// Step over the current line.
    #[tool(description = "Step over the current line (execute without stepping into functions)")]
    pub async fn dap_step_over(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("DAP step over");

        let lua_code = r#"
            require('dap').step_over()
            return vim.json.encode({ success = true, action = "step_over" })
        "#;

        let result = self
            .nvim()
            .execute_lua(lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    /// Step into the current function call.
    #[tool(description = "Step into the current function call")]
    pub async fn dap_step_into(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("DAP step into");

        let lua_code = r#"
            require('dap').step_into()
            return vim.json.encode({ success = true, action = "step_into" })
        "#;

        let result = self
            .nvim()
            .execute_lua(lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    /// Step out of the current function.
    #[tool(description = "Step out of the current function")]
    pub async fn dap_step_out(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("DAP step out");

        let lua_code = r#"
            require('dap').step_out()
            return vim.json.encode({ success = true, action = "step_out" })
        "#;

        let result = self
            .nvim()
            .execute_lua(lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    /// Terminate the debug session.
    #[tool(description = "Terminate the current debug session")]
    pub async fn dap_terminate(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("DAP terminate");

        let lua_code = r#"
            require('dap').terminate()
            return vim.json.encode({ success = true, action = "terminated" })
        "#;

        let result = self
            .nvim()
            .execute_lua(lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    /// Restart the debug session.
    #[tool(description = "Restart the current debug session")]
    pub async fn dap_restart(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("DAP restart");

        let lua_code = r#"
            require('dap').restart()
            return vim.json.encode({ success = true, action = "restarted" })
        "#;

        let result = self
            .nvim()
            .execute_lua(lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    /// Run to cursor position.
    #[tool(description = "Run until the cursor position is reached")]
    pub async fn dap_run_to_cursor(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("DAP run to cursor");

        let lua_code = r#"
            require('dap').run_to_cursor()
            return vim.json.encode({ success = true, action = "run_to_cursor" })
        "#;

        let result = self
            .nvim()
            .execute_lua(lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    // ========================================================================
    // Inspection
    // ========================================================================

    /// Get the current debug session status.
    #[tool(description = "Get the current debug session status (running, paused, stopped)")]
    pub async fn dap_status(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("Getting DAP status");

        let lua_code = r#"
            local dap = require('dap')
            local session = dap.session()

            if not session then
                return vim.json.encode({
                    active = false,
                    status = "no_session"
                })
            end

            return vim.json.encode({
                active = true,
                status = session.stopped_thread_id and "paused" or "running",
                thread_id = session.stopped_thread_id,
                config_name = session.config and session.config.name or nil
            })
        "#;

        let result = self
            .nvim()
            .execute_lua(lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    /// Get current stack trace.
    #[tool(description = "Get the current stack trace when paused at a breakpoint")]
    pub async fn dap_stack_trace(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("Getting DAP stack trace");

        let lua_code = r#"
            local dap = require('dap')
            local session = dap.session()

            if not session then
                return vim.json.encode({ error = "No active debug session" })
            end

            if not session.stopped_thread_id then
                return vim.json.encode({ error = "Not paused at breakpoint" })
            end

            local frames = {}
            local current_frame = session.current_frame

            if current_frame then
                -- Get all frames from the current thread
                local thread = session.threads[session.stopped_thread_id]
                if thread and thread.frames then
                    for i, frame in ipairs(thread.frames) do
                        table.insert(frames, {
                            id = frame.id,
                            name = frame.name,
                            source = frame.source and frame.source.path or "unknown",
                            line = frame.line,
                            column = frame.column,
                            is_current = (current_frame.id == frame.id)
                        })
                    end
                end
            end

            return vim.json.encode({
                thread_id = session.stopped_thread_id,
                frames = frames
            })
        "#;

        let result = self
            .nvim()
            .execute_lua(lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    /// Get local variables in the current scope.
    #[tool(description = "Get local variables in the current debug scope")]
    pub async fn dap_scopes(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("Getting DAP scopes/variables");

        let lua_code = r#"
            local dap = require('dap')
            local session = dap.session()

            if not session then
                return vim.json.encode({ error = "No active debug session" })
            end

            if not session.current_frame then
                return vim.json.encode({ error = "No current frame" })
            end

            local scopes = {}
            local frame = session.current_frame

            -- Request scopes for current frame
            if frame.scopes then
                for _, scope in ipairs(frame.scopes) do
                    local vars = {}
                    if scope.variables then
                        for _, var in ipairs(scope.variables) do
                            table.insert(vars, {
                                name = var.name,
                                value = var.value,
                                type = var.type,
                                variables_reference = var.variablesReference
                            })
                        end
                    end
                    table.insert(scopes, {
                        name = scope.name,
                        variables = vars
                    })
                end
            end

            return vim.json.encode({
                frame_id = frame.id,
                frame_name = frame.name,
                scopes = scopes
            })
        "#;

        let result = self
            .nvim()
            .execute_lua(lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    /// Evaluate an expression in the current debug context.
    #[tool(description = "Evaluate an expression in the current debug context")]
    pub async fn dap_eval(
        &self,
        Parameters(params): Parameters<EvalParams>,
    ) -> Result<CallToolResult, McpError> {
        tracing::debug!(expression = %params.expression, "DAP eval");

        let lua_code = format!(
            r#"
            local dap = require('dap')
            local session = dap.session()

            if not session then
                return vim.json.encode({{ error = "No active debug session" }})
            end

            local expression = "{}"

            -- Use dap.repl to evaluate
            local result = nil
            local err = nil

            session:evaluate(expression, function(err_inner, resp)
                if err_inner then
                    err = err_inner
                else
                    result = resp
                end
            end)

            -- Wait a bit for async response (hacky but works)
            vim.wait(1000, function() return result ~= nil or err ~= nil end, 10)

            if err then
                return vim.json.encode({{ error = tostring(err) }})
            elseif result then
                return vim.json.encode({{
                    expression = expression,
                    result = result.result,
                    type = result.type,
                    variables_reference = result.variablesReference
                }})
            else
                return vim.json.encode({{ error = "Evaluation timed out" }})
            end
            "#,
            params.expression.replace('\\', "\\\\").replace('"', "\\\""),
        );

        let result = self
            .nvim()
            .execute_lua(&lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    /// Open the DAP REPL.
    #[tool(description = "Open the DAP REPL for interactive debugging")]
    pub async fn dap_repl_open(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("Opening DAP REPL");

        let lua_code = r#"
            require('dap').repl.open()
            return vim.json.encode({ success = true, action = "repl_opened" })
        "#;

        let result = self
            .nvim()
            .execute_lua(lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }

    /// List available DAP configurations for the current filetype.
    #[tool(description = "List available DAP configurations for the current filetype")]
    pub async fn dap_list_configs(&self) -> Result<CallToolResult, McpError> {
        tracing::debug!("Listing DAP configurations");

        let lua_code = r#"
            local dap = require('dap')
            local ft = vim.bo.filetype
            local configs = dap.configurations[ft] or {}

            local result = {
                filetype = ft,
                configurations = {}
            }

            for _, config in ipairs(configs) do
                table.insert(result.configurations, {
                    name = config.name,
                    type = config.type,
                    request = config.request
                })
            end

            return vim.json.encode(result)
        "#;

        let result = self
            .nvim()
            .execute_lua(lua_code)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;

        Ok(CallToolResult::success(nvim_result_to_content(result)))
    }
}
