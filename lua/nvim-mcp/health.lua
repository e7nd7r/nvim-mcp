-- nvim-mcp: Health check module
--
-- Run with :checkhealth nvim-mcp

local M = {}

function M.check()
  vim.health.start('nvim-mcp')

  -- Check Neovim version
  if vim.fn.has('nvim-0.9') == 1 then
    vim.health.ok('Neovim >= 0.9')
  else
    vim.health.error('Neovim >= 0.9 required')
  end

  -- Check configuration
  local config = require('nvim-mcp.config')
  vim.health.ok('Configuration loaded')
  vim.health.info('  mcp.nvim_dir: ' .. config.options.mcp.nvim_dir)
  vim.health.info('  mcp.auto_start: ' .. tostring(config.options.mcp.auto_start))
  vim.health.info('  explainer.explanations_dir: ' .. config.options.explainer.explanations_dir)

  -- Check .nvim directory
  local socket = require('nvim-mcp.mcp.socket')
  if socket.nvim_dir_exists() then
    vim.health.ok('.nvim/ directory exists at: ' .. socket.get_project_root() .. '/.nvim')
  else
    vim.health.info('.nvim/ directory not found (create it to enable MCP socket)')
  end

  -- Check socket status
  local ok, nvim_mcp = pcall(require, 'nvim-mcp')
  if ok and rawget(nvim_mcp, 'mcp') and nvim_mcp.mcp.socket_path then
    vim.health.ok('MCP socket active: ' .. nvim_mcp.mcp.socket_path)
  else
    vim.health.info('MCP socket not started')
  end

  -- Check for optional dependencies
  local has_dap = pcall(require, 'dap')
  if has_dap then
    vim.health.ok('nvim-dap available (DAP features enabled)')
  else
    vim.health.info('nvim-dap not installed (DAP features will be unavailable)')
  end

  -- Check for explanations directory
  local explanations_dir = vim.fn.getcwd() .. '/' .. config.options.explainer.explanations_dir
  if vim.fn.isdirectory(explanations_dir) == 1 then
    local files = vim.fn.glob(explanations_dir .. '/*.json', false, true)
    vim.health.ok('Explanations directory exists with ' .. #files .. ' file(s)')
  else
    vim.health.info('Explanations directory not found: ' .. explanations_dir)
  end

  -- Check for nui.nvim (required for explainer UI)
  local has_nui = pcall(require, 'nui.layout')
  if has_nui then
    vim.health.ok('nui.nvim available (explainer UI enabled)')
  else
    vim.health.warn('nui.nvim not installed (explainer UI will not work)')
  end

  -- Check for render-markdown.nvim (required for explainer)
  local has_render_md = pcall(require, 'render-markdown')
  if has_render_md then
    vim.health.ok('render-markdown.nvim available')
  else
    vim.health.warn('render-markdown.nvim not installed (markdown rendering disabled)')
  end

  -- Check for mermaid-ascii CLI (optional)
  local mermaid_path = vim.fn.exepath('mermaid-ascii')
  if mermaid_path ~= '' then
    vim.health.ok('mermaid-ascii CLI found: ' .. mermaid_path)
  else
    vim.health.warn('mermaid-ascii CLI not installed (mermaid diagrams will show as raw code)')
    vim.health.info('  Install from: https://github.com/AlexanderGrooff/mermaid-ascii')
  end
end

return M
