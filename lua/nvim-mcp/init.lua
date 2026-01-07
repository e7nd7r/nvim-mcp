-- nvim-mcp: Neovim plugin for MCP integration
--
-- Provides AI assistants with structured access to Neovim via MCP.
-- Submodules are lazy-loaded on first access.
--
-- Usage:
--   local nvim_mcp = require('nvim-mcp')
--   nvim_mcp.mcp.start()           -- Start MCP socket
--   nvim_mcp.explainer.play('id')  -- Play an explanation

local M = {}

---@class NvimMcp
---@field mcp NvimMcpMcp MCP socket management
---@field explainer NvimMcpExplainer Code explanations (DES-001)

-- Submodules (lazy-loaded on first access)
local submodules = {
  mcp = 'nvim-mcp.mcp',
  explainer = 'nvim-mcp.explainer',
}

-- Lazy-load submodules via metatable
setmetatable(M, {
  __index = function(t, key)
    if submodules[key] then
      -- Load and cache the submodule
      t[key] = require(submodules[key])
      return t[key]
    end
  end,
})

--- Setup the plugin with user configuration
---@param opts? NvimMcpConfig
function M.setup(opts)
  local config = require('nvim-mcp.config')
  local ok, err = config.setup(opts)

  if not ok then
    return
  end

  -- Create user commands
  M.setup_commands()

  -- Setup keymaps if configured
  M.setup_keymaps()

  -- Auto-start MCP socket if configured and .nvim/ exists
  if config.options.mcp.auto_start then
    local socket = require('nvim-mcp.mcp.socket')
    if socket.nvim_dir_exists() then
      -- Defer to avoid blocking startup
      vim.defer_fn(function()
        M.mcp.start()
      end, 10)
    end
  end
end

--- Setup user commands
function M.setup_commands()
  vim.api.nvim_create_user_command('ExplainerNext', function()
    M.explainer.next()
  end, { desc = 'Go to next explainer step' })

  vim.api.nvim_create_user_command('ExplainerPrev', function()
    M.explainer.prev()
  end, { desc = 'Go to previous explainer step' })

  vim.api.nvim_create_user_command('ExplainerStop', function()
    M.explainer.stop()
  end, { desc = 'Stop the explainer' })

  vim.api.nvim_create_user_command('ExplainerPick', function()
    local list = M.explainer.list()
    local picker = require('nvim-mcp.explainer.ui.picker')
    picker.show(list)
  end, { desc = 'Pick an explanation to play' })

  vim.api.nvim_create_user_command('ExplainerPlay', function(cmd_opts)
    if cmd_opts.args and cmd_opts.args ~= '' then
      M.explainer.play(cmd_opts.args)
    else
      -- No arg provided, show picker
      local list = M.explainer.list()
      local picker = require('nvim-mcp.explainer.ui.picker')
      picker.show(list)
    end
  end, {
    desc = 'Play an explanation by ID',
    nargs = '?',
    complete = function()
      local list = M.explainer.list()
      local ids = {}
      for _, exp in ipairs(list) do
        table.insert(ids, exp.id)
      end
      return ids
    end,
  })
end

--- Setup keymaps based on config
function M.setup_keymaps()
  local config = require('nvim-mcp.config')
  local keymaps = config.options.explainer.keymaps

  if keymaps == false then
    return
  end

  local opts = { silent = true }

  if keymaps.next then
    vim.keymap.set('n', keymaps.next, function()
      M.explainer.next()
    end, vim.tbl_extend('force', opts, { desc = 'Explainer: next step' }))
  end

  if keymaps.prev then
    vim.keymap.set('n', keymaps.prev, function()
      M.explainer.prev()
    end, vim.tbl_extend('force', opts, { desc = 'Explainer: prev step' }))
  end

  if keymaps.stop then
    vim.keymap.set('n', keymaps.stop, function()
      M.explainer.stop()
    end, vim.tbl_extend('force', opts, { desc = 'Explainer: stop' }))
  end

  if keymaps.pick then
    vim.keymap.set('n', keymaps.pick, function()
      local list = M.explainer.list()
      local picker = require('nvim-mcp.explainer.ui.picker')
      picker.show(list)
    end, vim.tbl_extend('force', opts, { desc = 'Explainer: pick' }))
  end
end

return M
