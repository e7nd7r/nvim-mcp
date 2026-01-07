-- nvim-mcp: Plugin entry point
--
-- This file runs on Neovim startup. Keep it minimal - only define
-- commands, autocmds, and keymaps here. Actual logic is lazy-loaded.

if vim.g.loaded_nvim_mcp then
  return
end
vim.g.loaded_nvim_mcp = true

-- Scoped command with subcommands
vim.api.nvim_create_user_command('NvimMcp', function(opts)
  local args = vim.split(opts.args, '%s+', { trimempty = true })
  local subcmd = args[1] or 'status'
  table.remove(args, 1)

  local subcmds = {
    -- MCP socket management
    start = function()
      require('nvim-mcp').mcp.start()
    end,
    stop = function()
      require('nvim-mcp').mcp.stop()
    end,
    status = function()
      require('nvim-mcp').mcp.print_status()
    end,

    -- Explainer commands
    list = function()
      local ok, explainer = pcall(function()
        return require('nvim-mcp').explainer
      end)
      if ok and explainer and explainer.list then
        local explanations = explainer.list()
        local picker = require('nvim-mcp.explainer.ui.picker')
        picker.show(explanations)
      else
        vim.notify('nvim-mcp: explainer module not available', vim.log.levels.WARN)
      end
    end,
    play = function()
      local id = args[1]
      local step = args[2] and tonumber(args[2])
      if not id then
        -- No ID provided, show picker
        local ok, explainer = pcall(function()
          return require('nvim-mcp').explainer
        end)
        if ok and explainer and explainer.list then
          local explanations = explainer.list()
          local picker = require('nvim-mcp.explainer.ui.picker')
          picker.show(explanations)
        end
        return
      end
      local ok, explainer = pcall(function()
        return require('nvim-mcp').explainer
      end)
      if ok and explainer and explainer.play then
        explainer.play(id, step)
      else
        vim.notify('nvim-mcp: explainer module not available', vim.log.levels.WARN)
      end
    end,
    ['next'] = function()
      local ok, explainer = pcall(function()
        return require('nvim-mcp').explainer
      end)
      if ok and explainer and explainer.next then
        explainer.next()
      end
    end,
    prev = function()
      local ok, explainer = pcall(function()
        return require('nvim-mcp').explainer
      end)
      if ok and explainer and explainer.prev then
        explainer.prev()
      end
    end,
    close = function()
      local ok, explainer = pcall(function()
        return require('nvim-mcp').explainer
      end)
      if ok and explainer and explainer.stop then
        explainer.stop()
      end
    end,
  }

  local fn = subcmds[subcmd]
  if fn then
    fn()
  else
    vim.notify('nvim-mcp: Unknown subcommand: ' .. subcmd, vim.log.levels.ERROR)
    print('Available: start, stop, status, list, play, next, prev, close')
  end
end, {
  nargs = '*',
  complete = function(_, line)
    local subcmds = { 'start', 'stop', 'status', 'list', 'play', 'next', 'prev', 'close' }
    local args = vim.split(line, '%s+', { trimempty = true })

    -- Complete subcommand
    if #args <= 2 then
      local prefix = args[2] or ''
      return vim.tbl_filter(function(cmd)
        return cmd:find(prefix, 1, true) == 1
      end, subcmds)
    end

    -- Complete play argument (list explanation IDs)
    if args[2] == 'play' and #args == 3 then
      local ok, explainer = pcall(function()
        return require('nvim-mcp').explainer
      end)
      if ok and explainer and explainer.list then
        local explanations = explainer.list()
        local ids = {}
        for _, exp in ipairs(explanations) do
          table.insert(ids, exp.id)
        end
        local prefix = args[3] or ''
        return vim.tbl_filter(function(id)
          return id:find(prefix, 1, true) == 1
        end, ids)
      end
    end

    return {}
  end,
  desc = 'NvimMcp commands',
})

-- Plug mappings for user keybinds
vim.keymap.set('n', '<Plug>(nvim-mcp-next)', function()
  local ok, explainer = pcall(function()
    return require('nvim-mcp').explainer
  end)
  if ok and explainer and explainer.next then
    explainer.next()
  end
end, { desc = 'NvimMcp: Next explanation step' })

vim.keymap.set('n', '<Plug>(nvim-mcp-prev)', function()
  local ok, explainer = pcall(function()
    return require('nvim-mcp').explainer
  end)
  if ok and explainer and explainer.prev then
    explainer.prev()
  end
end, { desc = 'NvimMcp: Previous explanation step' })

vim.keymap.set('n', '<Plug>(nvim-mcp-close)', function()
  local ok, explainer = pcall(function()
    return require('nvim-mcp').explainer
  end)
  if ok and explainer and explainer.stop then
    explainer.stop()
  end
end, { desc = 'NvimMcp: Close explanation' })

-- Autocommands
local augroup = vim.api.nvim_create_augroup('nvim-mcp', { clear = true })

-- Auto-start if .nvim/ exists (deferred to avoid startup delay)
vim.api.nvim_create_autocmd('VimEnter', {
  group = augroup,
  callback = function()
    vim.defer_fn(function()
      -- Only auto-start if setup() hasn't been called
      -- (setup() handles auto-start itself)
      if not vim.g.nvim_mcp_setup_called then
        local config = require('nvim-mcp.config')
        if config.options.mcp.auto_start then
          local socket = require('nvim-mcp.mcp.socket')
          if socket.nvim_dir_exists() then
            require('nvim-mcp').mcp.start()
          end
        end
      end
    end, 100)
  end,
})

-- Cleanup socket on exit
vim.api.nvim_create_autocmd('VimLeavePre', {
  group = augroup,
  callback = function()
    -- Safe cleanup - only if mcp module was loaded
    local ok, nvim_mcp = pcall(require, 'nvim-mcp')
    if ok and rawget(nvim_mcp, 'mcp') and nvim_mcp.mcp.socket_path then
      vim.fn.delete(nvim_mcp.mcp.socket_path)
    end
  end,
})
