-- nvim-mcp/explainer/ui/init.lua
-- UI coordinator - uses nui.Layout if available, falls back to simple panel

local M = {}

-- Check if nui.nvim is available
local has_nui = pcall(require, 'nui.layout')

--- Get the appropriate UI module
---@return table
local function get_ui_module()
  if has_nui then
    return require('nvim-mcp.explainer.ui.layout')
  else
    -- Fallback to simple panel
    return require('nvim-mcp.explainer.ui.panel')
  end
end

--- Show the explanation UI
---@param data table
function M.show(data)
  local ui = get_ui_module()
  ui.show(data)
end

--- Close all UI elements
function M.close()
  local ui = get_ui_module()
  ui.close()
end

--- Check if UI is open
---@return boolean
function M.is_open()
  local ui = get_ui_module()
  return ui.is_open()
end

return M
