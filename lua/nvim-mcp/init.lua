-- nvim-mcp: Neovim plugin for MCP integration
--
-- Creates a per-project socket in .nvim/ directory for MCP server connection.
-- The socket is automatically started when nvim opens in a directory with .nvim/
-- or when explicitly enabled.

local M = {}

--- Default configuration
M.config = {
  -- Directory name for nvim project files (relative to project root)
  nvim_dir = ".nvim",
  -- Socket filename
  socket_name = "nvim.sock",
  -- Auto-start socket if .nvim/ directory exists
  auto_start = true,
  -- Create .nvim/ directory if it doesn't exist (when manually calling setup)
  auto_create_dir = false,
  -- Show notifications
  notify = true,
}

--- Current socket path (nil if not listening)
M.socket_path = nil

--- Get the project root (directory where .nvim/ exists or cwd)
---@return string
local function get_project_root()
  -- Look for .nvim directory walking up from cwd
  local cwd = vim.fn.getcwd()
  local dir = cwd

  while dir ~= "/" do
    if vim.fn.isdirectory(dir .. "/" .. M.config.nvim_dir) == 1 then
      return dir
    end
    dir = vim.fn.fnamemodify(dir, ":h")
  end

  -- Fall back to cwd
  return cwd
end

--- Get the socket path for the current project
---@return string
local function get_socket_path()
  local root = get_project_root()
  return root .. "/" .. M.config.nvim_dir .. "/" .. M.config.socket_name
end

--- Check if .nvim directory exists in project
---@return boolean
local function nvim_dir_exists()
  local root = get_project_root()
  return vim.fn.isdirectory(root .. "/" .. M.config.nvim_dir) == 1
end

--- Start the MCP socket listener
---@return boolean success
function M.start()
  if M.socket_path then
    if M.config.notify then
      vim.notify("nvim-mcp: Already listening on " .. M.socket_path, vim.log.levels.WARN)
    end
    return false
  end

  local socket_path = get_socket_path()
  local nvim_dir = vim.fn.fnamemodify(socket_path, ":h")

  -- Create .nvim directory if needed
  if vim.fn.isdirectory(nvim_dir) == 0 then
    if M.config.auto_create_dir then
      vim.fn.mkdir(nvim_dir, "p")
    else
      if M.config.notify then
        vim.notify("nvim-mcp: " .. nvim_dir .. " does not exist. Create it or set auto_create_dir = true", vim.log.levels.ERROR)
      end
      return false
    end
  end

  -- Remove stale socket if it exists
  if vim.fn.filereadable(socket_path) == 1 or vim.fn.getftype(socket_path) == "socket" then
    vim.fn.delete(socket_path)
  end

  -- Start listening
  local ok, err = pcall(vim.fn.serverstart, socket_path)
  if not ok then
    if M.config.notify then
      vim.notify("nvim-mcp: Failed to start socket: " .. tostring(err), vim.log.levels.ERROR)
    end
    return false
  end

  -- Set restrictive permissions (owner only)
  vim.fn.system({ "chmod", "600", socket_path })

  M.socket_path = socket_path

  if M.config.notify then
    vim.notify("nvim-mcp: Listening on " .. socket_path, vim.log.levels.INFO)
  end

  return true
end

--- Stop the MCP socket listener
function M.stop()
  if not M.socket_path then
    if M.config.notify then
      vim.notify("nvim-mcp: Not currently listening", vim.log.levels.WARN)
    end
    return
  end

  pcall(vim.fn.serverstop, M.socket_path)
  vim.fn.delete(M.socket_path)

  if M.config.notify then
    vim.notify("nvim-mcp: Stopped listening on " .. M.socket_path, vim.log.levels.INFO)
  end

  M.socket_path = nil
end

--- Get current status
---@return table
function M.status()
  return {
    listening = M.socket_path ~= nil,
    socket_path = M.socket_path,
    project_root = get_project_root(),
    nvim_dir_exists = nvim_dir_exists(),
  }
end

--- Setup the plugin
---@param opts table|nil Configuration options
function M.setup(opts)
  -- Merge user config
  if opts then
    M.config = vim.tbl_deep_extend("force", M.config, opts)
  end

  -- Create user commands
  vim.api.nvim_create_user_command("McpStart", function()
    M.start()
  end, { desc = "Start MCP socket listener" })

  vim.api.nvim_create_user_command("McpStop", function()
    M.stop()
  end, { desc = "Stop MCP socket listener" })

  vim.api.nvim_create_user_command("McpStatus", function()
    local status = M.status()
    if status.listening then
      print("nvim-mcp: Listening on " .. status.socket_path)
    else
      print("nvim-mcp: Not listening")
    end
    print("  Project root: " .. status.project_root)
    print("  .nvim/ exists: " .. tostring(status.nvim_dir_exists))
  end, { desc = "Show MCP socket status" })

  -- Auto-cleanup on exit
  vim.api.nvim_create_autocmd("VimLeavePre", {
    group = vim.api.nvim_create_augroup("nvim-mcp", { clear = true }),
    callback = function()
      if M.socket_path then
        vim.fn.delete(M.socket_path)
      end
    end,
  })

  -- Auto-start if enabled and .nvim/ exists
  if M.config.auto_start and nvim_dir_exists() then
    -- Defer to avoid issues during startup
    vim.defer_fn(function()
      M.start()
    end, 100)
  end
end

return M
