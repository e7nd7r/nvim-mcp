-- nvim-mcp: Socket management
--
-- Handles the MCP socket lifecycle (start, stop, cleanup).

local M = {}

--- Get the project root (directory where .nvim/ exists or cwd)
---@return string
function M.get_project_root()
  local config = require('nvim-mcp.config')
  local nvim_dir = config.options.mcp.nvim_dir
  local cwd = vim.fn.getcwd()
  local dir = cwd

  -- Walk up looking for .nvim directory
  while dir ~= '/' do
    if vim.fn.isdirectory(dir .. '/' .. nvim_dir) == 1 then
      return dir
    end
    dir = vim.fn.fnamemodify(dir, ':h')
  end

  -- Fall back to cwd
  return cwd
end

--- Get the socket path for the current project
---@return string
function M.get_socket_path()
  local config = require('nvim-mcp.config')
  local root = M.get_project_root()
  return root .. '/' .. config.options.mcp.nvim_dir .. '/' .. config.options.mcp.socket_name
end

--- Check if .nvim directory exists in project
---@return boolean
function M.nvim_dir_exists()
  local config = require('nvim-mcp.config')
  local root = M.get_project_root()
  return vim.fn.isdirectory(root .. '/' .. config.options.mcp.nvim_dir) == 1
end

--- Start the socket listener
---@return string|nil socket_path Path if successful, nil on failure
---@return string|nil error Error message if failed
function M.start()
  local config = require('nvim-mcp.config')
  local socket_path = M.get_socket_path()
  local nvim_dir = vim.fn.fnamemodify(socket_path, ':h')

  -- Check if .nvim directory exists
  if vim.fn.isdirectory(nvim_dir) == 0 then
    return nil, nvim_dir .. ' does not exist'
  end

  -- Remove stale socket if it exists
  if vim.fn.filereadable(socket_path) == 1 or vim.fn.getftype(socket_path) == 'socket' then
    vim.fn.delete(socket_path)
  end

  -- Start listening
  local ok, err = pcall(vim.fn.serverstart, socket_path)
  if not ok then
    return nil, 'Failed to start socket: ' .. tostring(err)
  end

  -- Set restrictive permissions (owner only)
  vim.fn.system({ 'chmod', '600', socket_path })

  if config.options.mcp.notify then
    vim.notify('nvim-mcp: Listening on ' .. socket_path, vim.log.levels.INFO)
  end

  return socket_path, nil
end

--- Stop the socket listener
---@param socket_path string
function M.stop(socket_path)
  local config = require('nvim-mcp.config')

  pcall(vim.fn.serverstop, socket_path)
  vim.fn.delete(socket_path)

  if config.options.mcp.notify then
    vim.notify('nvim-mcp: Stopped listening on ' .. socket_path, vim.log.levels.INFO)
  end
end

return M
