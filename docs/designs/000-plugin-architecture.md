# DES-000: Plugin Foundation Architecture

| Field | Value |
|-------|-------|
| **Status** | Draft |
| **Created** | 2026-01-06 |
| **Author** | Claude (AI Assistant) |

## Overview

This design establishes the modular architecture for the nvim-mcp Neovim plugin. The plugin provides MCP (Model Context Protocol) integration with Neovim, enabling AI assistants to interact with the editor through a structured API.

## Goals

1. **Modular design**: Separate concerns into independent submodules
2. **Lazy loading**: Minimize startup impact by loading modules on-demand
3. **Extensibility**: Easy to add new features without modifying core
4. **Type safety**: LuaCATS annotations for IDE support and documentation
5. **Best practices**: Follow Neovim plugin conventions

## Directory Structure

```
nvim-mcp/
├── plugin/
│   └── nvim-mcp.lua              # Entry point (commands, autocmds only)
│
├── lua/nvim-mcp/
│   ├── init.lua                  # Public API with lazy-loaded submodules
│   ├── config.lua                # Global configuration
│   ├── health.lua                # :checkhealth integration
│   ├── utils.lua                 # Shared utilities
│   │
│   ├── mcp/                      # MCP socket management
│   │   ├── init.lua              # M.mcp public API
│   │   └── socket.lua            # Socket lifecycle
│   │
│   ├── dap/                      # Debug Adapter Protocol
│   │   ├── init.lua              # M.dap public API
│   │   ├── breakpoints.lua       # Breakpoint management
│   │   └── session.lua           # Debug session control
│   │
│   └── explainer/                # Code explanations (DES-001)
│       ├── init.lua              # M.explainer public API
│       ├── loader.lua            # Load/parse explanations
│       ├── state.lua             # Playback state machine
│       ├── ui/
│       │   ├── init.lua          # UI coordination
│       │   ├── panel.lua         # Explanation panel
│       │   └── highlights.lua    # Code highlighting
│       └── navigation.lua        # Step navigation
│
├── ftplugin/                     # Filetype-specific (future)
│
└── doc/
    └── nvim-mcp.txt              # Vimdoc help
```

## Core Module Pattern

### Main Entry Point

```lua
-- lua/nvim-mcp/init.lua
local M = {}

---@class NvimMcp
---@field mcp NvimMcpMcp
---@field dap NvimMcpDap
---@field explainer NvimMcpExplainer

-- Lazy-loaded submodules
local submodules = {
  mcp = 'nvim-mcp.mcp',
  dap = 'nvim-mcp.dap',
  explainer = 'nvim-mcp.explainer',
}

setmetatable(M, {
  __index = function(t, key)
    if submodules[key] then
      t[key] = require(submodules[key])
      return t[key]
    end
  end,
})

--- Setup the plugin with user configuration
---@param opts? NvimMcpConfig
function M.setup(opts)
  local config = require('nvim-mcp.config')
  config.setup(opts)

  -- Initialize only what's needed based on config
  if config.options.mcp.auto_start then
    M.mcp.start()
  end
end

return M
```

### Configuration Module

```lua
-- lua/nvim-mcp.config.lua
local M = {}

---@class NvimMcpConfig
---@field mcp NvimMcpMcpConfig
---@field dap NvimMcpDapConfig
---@field explainer NvimMcpExplainerConfig

---@class NvimMcpMcpConfig
---@field nvim_dir string Directory for nvim files (default: ".nvim")
---@field socket_name string Socket filename (default: "nvim.sock")
---@field auto_start boolean Auto-start if .nvim/ exists (default: true)
---@field notify boolean Show notifications (default: true)

---@class NvimMcpDapConfig
---@field auto_open_ui boolean Open DAP UI on session start (default: true)

---@class NvimMcpExplainerConfig
---@field explanations_dir string Directory for explanations (default: ".explanations")
---@field panel NvimMcpExplainerPanelConfig

---@class NvimMcpExplainerPanelConfig
---@field position "left"|"right"|"float" Panel position (default: "right")
---@field width number Panel width (default: 50)
---@field border string Border style (default: "rounded")

---@type NvimMcpConfig
M.defaults = {
  mcp = {
    nvim_dir = '.nvim',
    socket_name = 'nvim.sock',
    auto_start = true,
    notify = true,
  },
  dap = {
    auto_open_ui = true,
  },
  explainer = {
    explanations_dir = '.explanations',
    panel = {
      position = 'right',
      width = 50,
      border = 'rounded',
    },
  },
}

---@type NvimMcpConfig
M.options = vim.deepcopy(M.defaults)

--- Setup configuration
---@param opts? NvimMcpConfig
function M.setup(opts)
  M.options = vim.tbl_deep_extend('force', M.defaults, opts or {})

  -- Validate configuration
  vim.validate({
    ['mcp.nvim_dir'] = { M.options.mcp.nvim_dir, 'string' },
    ['mcp.socket_name'] = { M.options.mcp.socket_name, 'string' },
    ['mcp.auto_start'] = { M.options.mcp.auto_start, 'boolean' },
    ['explainer.panel.position'] = {
      M.options.explainer.panel.position,
      function(v)
        return vim.tbl_contains({ 'left', 'right', 'float' }, v)
      end,
      'one of: left, right, float',
    },
  })
end

return M
```

### Plugin Entry Point

```lua
-- plugin/nvim-mcp.lua
if vim.g.loaded_nvim_mcp then
  return
end
vim.g.loaded_nvim_mcp = true

-- Create scoped command with subcommands
vim.api.nvim_create_user_command('NvimMcp', function(opts)
  local args = vim.split(opts.args, '%s+', { trimempty = true })
  local subcmd = args[1] or 'status'
  table.remove(args, 1)

  local subcmds = {
    -- MCP subcommands
    start = function()
      require('nvim-mcp').mcp.start()
    end,
    stop = function()
      require('nvim-mcp').mcp.stop()
    end,
    status = function()
      require('nvim-mcp').mcp.status()
    end,

    -- Explainer subcommands
    list = function()
      require('nvim-mcp').explainer.list()
    end,
    play = function()
      local id = args[1]
      require('nvim-mcp').explainer.play(id)
    end,
    stop_explanation = function()
      require('nvim-mcp').explainer.stop()
    end,
    next = function()
      require('nvim-mcp').explainer.next()
    end,
    prev = function()
      require('nvim-mcp').explainer.prev()
    end,
  }

  local fn = subcmds[subcmd]
  if fn then
    fn()
  else
    vim.notify('Unknown subcommand: ' .. subcmd, vim.log.levels.ERROR)
  end
end, {
  nargs = '*',
  complete = function(_, line)
    local subcmds = {
      'start', 'stop', 'status',
      'list', 'play', 'stop_explanation', 'next', 'prev',
    }
    local args = vim.split(line, '%s+', { trimempty = true })
    if #args <= 2 then
      return vim.tbl_filter(function(cmd)
        return cmd:find(args[2] or '', 1, true) == 1
      end, subcmds)
    end
    return {}
  end,
  desc = 'NvimMcp commands',
})

-- Auto-start if .nvim/ exists (deferred to avoid startup delay)
vim.api.nvim_create_autocmd('VimEnter', {
  group = vim.api.nvim_create_augroup('nvim-mcp', { clear = true }),
  callback = function()
    vim.defer_fn(function()
      local config = require('nvim-mcp.config')
      if config.options.mcp.auto_start then
        -- Check if .nvim dir exists before starting
        local nvim_dir = vim.fn.getcwd() .. '/' .. config.options.mcp.nvim_dir
        if vim.fn.isdirectory(nvim_dir) == 1 then
          require('nvim-mcp').mcp.start()
        end
      end
    end, 10)
  end,
})

-- Cleanup on exit
vim.api.nvim_create_autocmd('VimLeavePre', {
  group = 'nvim-mcp',
  callback = function()
    -- Safe cleanup - only if module was loaded
    local ok, nvim_mcp = pcall(require, 'nvim-mcp')
    if ok and rawget(nvim_mcp, 'mcp') then
      nvim_mcp.mcp.stop()
    end
  end,
})
```

### Submodule Pattern

```lua
-- lua/nvim-mcp/mcp/init.lua
local M = {}

---@class NvimMcpMcp
---@field socket_path string|nil Current socket path

M.socket_path = nil

--- Start the MCP socket listener
---@return boolean success
function M.start()
  local socket = require('nvim-mcp.mcp.socket')
  local path, err = socket.start()
  if path then
    M.socket_path = path
    return true
  end
  return false
end

--- Stop the MCP socket listener
function M.stop()
  if M.socket_path then
    local socket = require('nvim-mcp.mcp.socket')
    socket.stop(M.socket_path)
    M.socket_path = nil
  end
end

--- Get current status
---@return {listening: boolean, socket_path: string|nil}
function M.status()
  local status = {
    listening = M.socket_path ~= nil,
    socket_path = M.socket_path,
  }

  local config = require('nvim-mcp.config')
  if config.options.mcp.notify then
    if status.listening then
      vim.notify('nvim-mcp: Listening on ' .. status.socket_path, vim.log.levels.INFO)
    else
      vim.notify('nvim-mcp: Not listening', vim.log.levels.INFO)
    end
  end

  return status
end

return M
```

### Health Check

```lua
-- lua/nvim-mcp/health.lua
local M = {}

function M.check()
  vim.health.start('nvim-mcp')

  -- Check Neovim version
  if vim.fn.has('nvim-0.9') == 1 then
    vim.health.ok('Neovim >= 0.9')
  else
    vim.health.error('Neovim >= 0.9 required')
  end

  -- Check socket status
  local ok, nvim_mcp = pcall(require, 'nvim-mcp')
  if ok and rawget(nvim_mcp, 'mcp') and nvim_mcp.mcp.socket_path then
    vim.health.ok('MCP socket active: ' .. nvim_mcp.mcp.socket_path)
  else
    vim.health.info('MCP socket not started')
  end

  -- Check for nvim-dap (optional dependency for dap module)
  local has_dap = pcall(require, 'dap')
  if has_dap then
    vim.health.ok('nvim-dap available')
  else
    vim.health.info('nvim-dap not installed (dap features disabled)')
  end
end

return M
```

## Usage Examples

### Basic Usage

```lua
-- In user config (e.g., lazy.nvim)
{
  'user/nvim-mcp',
  config = function()
    require('nvim-mcp').setup({
      mcp = {
        auto_start = true,
      },
      explainer = {
        panel = {
          position = 'right',
          width = 60,
        },
      },
    })
  end,
}
```

### Programmatic Access

```lua
local nvim_mcp = require('nvim-mcp')

-- MCP socket
nvim_mcp.mcp.start()
nvim_mcp.mcp.stop()

-- Explanations
nvim_mcp.explainer.play('auth-flow')
nvim_mcp.explainer.next()
nvim_mcp.explainer.prev()

-- DAP (when integrated)
nvim_mcp.dap.add_breakpoint('src/main.rs', 42)
```

### Commands

```vim
:NvimMcp start              " Start MCP socket
:NvimMcp stop               " Stop MCP socket
:NvimMcp status             " Show status

:NvimMcp list               " List explanations
:NvimMcp play auth-flow     " Play explanation
:NvimMcp next               " Next step
:NvimMcp prev               " Previous step
```

## Keymaps

The plugin exposes `<Plug>` mappings for users to bind:

```lua
-- Exposed by plugin
vim.keymap.set('n', '<Plug>(nvim-mcp-next)', function()
  require('nvim-mcp').explainer.next()
end)

vim.keymap.set('n', '<Plug>(nvim-mcp-prev)', function()
  require('nvim-mcp').explainer.prev()
end)

-- User binds in their config
vim.keymap.set('n', ']e', '<Plug>(nvim-mcp-next)')
vim.keymap.set('n', '[e', '<Plug>(nvim-mcp-prev)')
```

## Migration from Current Structure

The current `lua/nvim-mcp/init.lua` will be refactored:

| Current | New Location |
|---------|--------------|
| `M.config` | `lua/nvim-mcp/config.lua` |
| `M.start()` | `lua/nvim-mcp/mcp/init.lua` |
| `M.stop()` | `lua/nvim-mcp/mcp/init.lua` |
| `M.status()` | `lua/nvim-mcp/mcp/init.lua` |
| `get_project_root()` | `lua/nvim-mcp/mcp/socket.lua` |
| `get_socket_path()` | `lua/nvim-mcp/mcp/socket.lua` |

## Implementation Plan

1. [ ] Create `config.lua` with typed configuration
2. [ ] Create `mcp/` submodule (migrate current code)
3. [ ] Update `init.lua` with lazy-loading metatable
4. [ ] Create `plugin/nvim-mcp.lua` entry point
5. [ ] Add `health.lua` for `:checkhealth`
6. [ ] Create `explainer/` submodule (DES-001)
7. [ ] Add vimdoc documentation

## References

- [nvim-best-practices](https://github.com/nvim-neorocks/nvim-best-practices)
- [Structuring Neovim Lua Plugins](https://zignar.net/2022/11/06/structuring-neovim-lua-plugins/)
- [telescope.nvim](https://github.com/nvim-telescope/telescope.nvim) - Reference architecture
