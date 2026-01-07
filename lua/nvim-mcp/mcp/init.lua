-- nvim-mcp: MCP submodule
--
-- Public API for MCP socket management.
-- Access via: require('nvim-mcp').mcp

local M = {}

---@class NvimMcpMcp
---@field socket_path string|nil Current socket path (nil if not listening)

--- Current socket path (nil if not listening)
---@type string|nil
M.socket_path = nil

--- Start the MCP socket listener
---@return boolean success
function M.start()
  if M.socket_path then
    local config = require('nvim-mcp.config')
    if config.options.mcp.notify then
      vim.notify('nvim-mcp: Already listening on ' .. M.socket_path, vim.log.levels.WARN)
    end
    return false
  end

  local socket = require('nvim-mcp.mcp.socket')
  local path, err = socket.start()

  if path then
    M.socket_path = path
    return true
  else
    local config = require('nvim-mcp.config')
    if config.options.mcp.notify then
      vim.notify('nvim-mcp: ' .. (err or 'Unknown error'), vim.log.levels.ERROR)
    end
    return false
  end
end

--- Stop the MCP socket listener
function M.stop()
  if not M.socket_path then
    local config = require('nvim-mcp.config')
    if config.options.mcp.notify then
      vim.notify('nvim-mcp: Not currently listening', vim.log.levels.WARN)
    end
    return
  end

  local socket = require('nvim-mcp.mcp.socket')
  socket.stop(M.socket_path)
  M.socket_path = nil
end

--- Get current status
---@return NvimMcpMcpStatus
function M.status()
  local socket = require('nvim-mcp.mcp.socket')

  ---@class NvimMcpMcpStatus
  ---@field listening boolean
  ---@field socket_path string|nil
  ---@field project_root string
  ---@field nvim_dir_exists boolean
  return {
    listening = M.socket_path ~= nil,
    socket_path = M.socket_path,
    project_root = socket.get_project_root(),
    nvim_dir_exists = socket.nvim_dir_exists(),
  }
end

--- Print status to messages
function M.print_status()
  local status = M.status()

  if status.listening then
    print('nvim-mcp: Listening on ' .. status.socket_path)
  else
    print('nvim-mcp: Not listening')
  end
  print('  Project root: ' .. status.project_root)
  print('  .nvim/ exists: ' .. tostring(status.nvim_dir_exists))
end

return M
