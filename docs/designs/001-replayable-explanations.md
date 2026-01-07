# DES-001: Replayable Code Explanations

| Field | Value |
|-------|-------|
| **Status** | Draft |
| **Created** | 2026-01-06 |
| **Updated** | 2026-01-06 |
| **Author** | Claude (AI Assistant) |
| **Depends On** | DES-000 (Plugin Architecture) |

## Overview

The explainer module enables AI-generated, step-by-step code explanations that can be stored in projects and replayed interactively. Each explanation guides users through code features with synchronized panel content and code highlighting.

## Problem Statement

Understanding complex codebases is challenging. Developers need to:
- Trace execution flow across multiple files
- Understand how features are implemented
- Onboard to new projects quickly
- Document code for future reference

Current solutions (comments, READMEs, videos) are either static, disconnected from code, or non-interactive.

## Goals

1. **Persistent**: Store explanations in project for reuse
2. **Interactive**: Step through with code highlighting
3. **AI-generated**: Model creates explanations via MCP tools
4. **Visual**: Panel shows formatted content alongside code

## Dependencies

### Required

| Library | Purpose |
|---------|---------|
| [nui.nvim](https://github.com/MunifTanjim/nui.nvim) | UI components (Layout, Split, Tree) |
| [render-markdown.nvim](https://github.com/MeanderingProgrammer/render-markdown.nvim) | Markdown rendering in panel |

### Optional

| Tool | Purpose | Fallback |
|------|---------|----------|
| [mermaid-ascii](https://github.com/AlexanderGrooff/mermaid-ascii) | Render mermaid diagrams as ASCII | Show raw ```mermaid``` code block |

## Module Structure

```
lua/nvim-mcp/explainer/
├── init.lua              # Public API (M.explainer)
├── loader.lua            # Load/parse/validate JSON files
├── state.lua             # Playback state machine
├── mermaid.lua           # Mermaid-to-ASCII rendering (optional CLI)
├── ui/
│   ├── init.lua          # UI coordinator (nui.Layout)
│   ├── steps.lua         # Steps panel (nui.Split + NuiTree)
│   ├── content.lua       # Content panel (nui.Split + markdown)
│   └── highlights.lua    # Extmarks for code regions
└── navigation.lua        # Step traversal logic
```

## Data Format

### Storage Location

```
project/
├── .explanations/
│   ├── index.json              # Optional catalog
│   ├── auth-flow.json
│   └── dag-execution.json
└── src/
```

### Explanation Schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "type": "object",
  "required": ["id", "title", "steps"],
  "properties": {
    "id": {
      "type": "string",
      "pattern": "^[a-z0-9-]+$",
      "description": "Unique identifier (kebab-case)"
    },
    "title": {
      "type": "string",
      "description": "Human-readable title"
    },
    "description": {
      "type": "string",
      "description": "Brief summary"
    },
    "created": {
      "type": "string",
      "format": "date-time"
    },
    "author": {
      "type": "string"
    },
    "tags": {
      "type": "array",
      "items": { "type": "string" }
    },
    "steps": {
      "type": "array",
      "minItems": 1,
      "items": {
        "$ref": "#/$defs/step"
      }
    }
  },
  "$defs": {
    "step": {
      "type": "object",
      "required": ["id", "title", "content"],
      "properties": {
        "id": { "type": "string" },
        "title": { "type": "string" },
        "content": {
          "type": "string",
          "description": "Markdown content"
        },
        "markers": {
          "type": "array",
          "items": { "$ref": "#/$defs/marker" }
        }
      }
    },
    "marker": {
      "type": "object",
      "required": ["file", "start_line", "end_line"],
      "properties": {
        "file": { "type": "string" },
        "start_line": { "type": "integer", "minimum": 1 },
        "end_line": { "type": "integer", "minimum": 1 },
        "highlight_type": {
          "type": "string",
          "enum": ["primary", "secondary", "context"],
          "default": "primary"
        }
      }
    }
  }
}
```

### Example Explanation

```json
{
  "id": "auth-flow",
  "title": "Authentication Flow",
  "description": "How user authentication works from login to session creation",
  "created": "2026-01-06T10:30:00Z",
  "author": "claude",
  "tags": ["auth", "security", "api"],
  "steps": [
    {
      "id": "step-1",
      "title": "Request Entry Point",
      "content": "Authentication requests enter through the `/login` endpoint.\n\nThe handler extracts credentials from the request body and validates the format before proceeding.",
      "markers": [
        {
          "file": "src/routes/auth.rs",
          "start_line": 42,
          "end_line": 58,
          "highlight_type": "primary"
        }
      ]
    },
    {
      "id": "step-2",
      "title": "Credential Verification",
      "content": "Credentials are verified against the database using **bcrypt** comparison.\n\nThe `verify_password` function handles timing-safe comparison to prevent timing attacks.",
      "markers": [
        {
          "file": "src/services/auth.rs",
          "start_line": 120,
          "end_line": 145,
          "highlight_type": "primary"
        },
        {
          "file": "src/repositories/user.rs",
          "start_line": 30,
          "end_line": 42,
          "highlight_type": "secondary"
        }
      ]
    }
  ]
}
```

## Module Implementation

### Public API

```lua
-- lua/nvim-mcp/explainer/init.lua
local M = {}

---@class NvimMcpExplainer
---@field current Explanation|nil Currently loaded explanation
---@field step_index integer Current step (1-indexed)

M.current = nil
M.step_index = 0

--- List available explanations
---@return ExplanationMeta[]
function M.list()
  local loader = require('nvim-mcp.explainer.loader')
  return loader.list_all()
end

--- Load and play an explanation
---@param id string Explanation ID
---@param step? integer Starting step (default: 1)
---@return boolean success
function M.play(id, step)
  local loader = require('nvim-mcp.explainer.loader')
  local explanation, err = loader.load(id)
  if not explanation then
    vim.notify('Explainer: ' .. (err or 'Unknown error'), vim.log.levels.ERROR)
    return false
  end

  M.current = explanation
  M.step_index = 0
  M.goto_step(step or 1)
  return true
end

--- Stop current explanation
function M.stop()
  if not M.current then return end

  local ui = require('nvim-mcp.explainer.ui')
  ui.close()

  local highlights = require('nvim-mcp.explainer.ui.highlights')
  highlights.clear_all()

  M.current = nil
  M.step_index = 0
end

--- Go to next step
---@return boolean success
function M.next()
  if not M.current then return false end
  return M.goto_step(M.step_index + 1)
end

--- Go to previous step
---@return boolean success
function M.prev()
  if not M.current then return false end
  return M.goto_step(M.step_index - 1)
end

--- Go to specific step
---@param step integer Step number (1-indexed)
---@return boolean success
function M.goto_step(step)
  if not M.current then return false end
  if step < 1 or step > #M.current.steps then return false end

  M.step_index = step
  local state = require('nvim-mcp.explainer.state')
  state.apply_step(M.current, step)
  return true
end

--- Get current state
---@return {active: boolean, id: string|nil, step: integer, total: integer}
function M.state()
  return {
    active = M.current ~= nil,
    id = M.current and M.current.id,
    step = M.step_index,
    total = M.current and #M.current.steps or 0,
  }
end

return M
```

### Loader Module

```lua
-- lua/nvim-mcp/explainer/loader.lua
local M = {}

---@class Explanation
---@field id string
---@field title string
---@field description string|nil
---@field steps Step[]

---@class Step
---@field id string
---@field title string
---@field content string
---@field markers Marker[]|nil

---@class Marker
---@field file string
---@field start_line integer
---@field end_line integer
---@field highlight_type "primary"|"secondary"|"context"

---@class ExplanationMeta
---@field id string
---@field title string
---@field description string|nil
---@field step_count integer

--- Get explanations directory
---@return string
local function get_dir()
  local config = require('nvim-mcp.config')
  return vim.fn.getcwd() .. '/' .. config.options.explainer.explanations_dir
end

--- List all available explanations
---@return ExplanationMeta[]
function M.list_all()
  local dir = get_dir()
  if vim.fn.isdirectory(dir) == 0 then
    return {}
  end

  local results = {}
  local files = vim.fn.glob(dir .. '/*.json', false, true)

  for _, file in ipairs(files) do
    local content = vim.fn.readfile(file)
    local ok, data = pcall(vim.json.decode, table.concat(content, '\n'))
    if ok and data.id then
      table.insert(results, {
        id = data.id,
        title = data.title or data.id,
        description = data.description,
        step_count = data.steps and #data.steps or 0,
      })
    end
  end

  return results
end

--- Load an explanation by ID
---@param id string
---@return Explanation|nil, string|nil error
function M.load(id)
  local dir = get_dir()
  local filepath = dir .. '/' .. id .. '.json'

  if vim.fn.filereadable(filepath) == 0 then
    return nil, 'Explanation not found: ' .. id
  end

  local content = vim.fn.readfile(filepath)
  local ok, data = pcall(vim.json.decode, table.concat(content, '\n'))

  if not ok then
    return nil, 'Invalid JSON: ' .. filepath
  end

  -- Validate required fields
  if not data.id or not data.steps then
    return nil, 'Missing required fields (id, steps)'
  end

  -- Normalize markers
  for _, step in ipairs(data.steps) do
    step.markers = step.markers or {}
    for _, marker in ipairs(step.markers) do
      marker.highlight_type = marker.highlight_type or 'primary'
    end
  end

  return data, nil
end

--- Save an explanation
---@param explanation Explanation
---@return boolean success, string|nil error
function M.save(explanation)
  local dir = get_dir()

  -- Create directory if needed
  if vim.fn.isdirectory(dir) == 0 then
    vim.fn.mkdir(dir, 'p')
  end

  local filepath = dir .. '/' .. explanation.id .. '.json'
  local json = vim.json.encode(explanation)

  -- Pretty print
  local ok, pretty = pcall(function()
    return vim.fn.system({ 'jq', '.' }, json)
  end)

  local content = (ok and vim.v.shell_error == 0) and pretty or json
  vim.fn.writefile(vim.split(content, '\n'), filepath)

  return true, nil
end

return M
```

### State Module

```lua
-- lua/nvim-mcp/explainer/state.lua
local M = {}

--- Apply a step (open panel, highlight code)
---@param explanation Explanation
---@param step_index integer
function M.apply_step(explanation, step_index)
  local step = explanation.steps[step_index]
  if not step then return end

  local ui = require('nvim-mcp.explainer.ui')
  local highlights = require('nvim-mcp.explainer.ui.highlights')

  -- Clear previous highlights
  highlights.clear_all()

  -- Open files and apply highlights
  local config = require('nvim-mcp.config')
  if config.options.explainer.auto_open_files ~= false then
    for _, marker in ipairs(step.markers or {}) do
      M.open_and_highlight(marker)
    end
  end

  -- Update panel
  ui.show({
    title = explanation.title,
    step_index = step_index,
    total_steps = #explanation.steps,
    step = step,
  })
end

--- Open file and apply highlight
---@param marker Marker
function M.open_and_highlight(marker)
  local highlights = require('nvim-mcp.explainer.ui.highlights')

  -- Resolve relative paths
  local filepath = marker.file
  if not vim.startswith(filepath, '/') then
    filepath = vim.fn.getcwd() .. '/' .. filepath
  end

  -- Open file in a window (not the panel)
  local wins = vim.api.nvim_list_wins()
  for _, win in ipairs(wins) do
    local buf = vim.api.nvim_win_get_buf(win)
    local bufname = vim.api.nvim_buf_get_name(buf)
    -- Skip panel windows
    if not bufname:match('nvim%-mcp://') then
      vim.api.nvim_set_current_win(win)
      break
    end
  end

  -- Open file
  vim.cmd('edit ' .. vim.fn.fnameescape(filepath))

  -- Apply highlight
  local bufnr = vim.api.nvim_get_current_buf()
  highlights.apply(bufnr, marker)

  -- Center on highlighted region
  vim.api.nvim_win_set_cursor(0, { marker.start_line, 0 })
  vim.cmd('normal! zz')
end

return M
```

## UI Layout

```
┌─────────────────────────────────────────┬────────────────────┐
│                                         │   Steps           │
│  Code Window (existing)                 │  ┌────────────────┐│
│                                         │  │  1 Entry Point││
│  [highlighted code region]              │  │  2 Validate   ││
│                                         │  │  3 Verify     ││
│                                         │  │  4 Session    ││
│                                         │  │  5 Response   ││
│                                         │  └────────────────┘│
│                                         │                    │
├─────────────────────────────────────────┴────────────────────┤
│   Authentication Flow                              Step 3/5 │
│                                                              │
│  ## Credential Verification                                  │
│                                                              │
│  Credentials are verified against the database using         │
│  **bcrypt** comparison...                                    │
│                                                              │
│   src/services/auth.rs:120-145                              │
│                                                              │
│  󰁍 Prev  󰁔 Next   Jump  󰅖 Close                             │
└──────────────────────────────────────────────────────────────┘
```

### Step Icons (Nerd Fonts)

| State | Icon | Code |
|-------|------|------|
| Pending | `` | `\u{e0b1}` |
| Current | `` | `\u{eb8c}` |
| Done | `` | `\u{f058}` |

### nui.nvim Layout Structure

```lua
-- Top-level layout: vertical split (top: code+steps, bottom: content)
local Layout = require('nui.layout')
local Split = require('nui.split')

local layout = Layout(
  { position = 'bottom', size = '30%' },
  Layout.Box({
    Layout.Box(content_panel, { size = '100%' }),
  }, { dir = 'row' })
)
```

### UI Panel

```lua
-- lua/nvim-mcp/explainer/ui/content.lua
local M = {}

---@type integer|nil
M.bufnr = nil
---@type integer|nil
M.winnr = nil

--- Create or get panel buffer
---@return integer bufnr
local function get_or_create_buf()
  if M.bufnr and vim.api.nvim_buf_is_valid(M.bufnr) then
    return M.bufnr
  end

  M.bufnr = vim.api.nvim_create_buf(false, true)
  vim.api.nvim_buf_set_name(M.bufnr, 'nvim-mcp://explanation')
  vim.bo[M.bufnr].buftype = 'nofile'
  vim.bo[M.bufnr].bufhidden = 'hide'
  vim.bo[M.bufnr].swapfile = false
  vim.bo[M.bufnr].filetype = 'markdown'

  -- Panel keymaps
  local opts = { buffer = M.bufnr, silent = true }
  vim.keymap.set('n', 'q', function()
    require('nvim-mcp').explainer.stop()
  end, opts)
  vim.keymap.set('n', '<Right>', function()
    require('nvim-mcp').explainer.next()
  end, opts)
  vim.keymap.set('n', '<Left>', function()
    require('nvim-mcp').explainer.prev()
  end, opts)
  vim.keymap.set('n', 'l', function()
    require('nvim-mcp').explainer.next()
  end, opts)
  vim.keymap.set('n', 'h', function()
    require('nvim-mcp').explainer.prev()
  end, opts)
  vim.keymap.set('n', '<CR>', function()
    -- Jump to primary marker
    local state = require('nvim-mcp').explainer.state()
    if state.active then
      local exp = require('nvim-mcp').explainer.current
      local step = exp.steps[state.step]
      if step and step.markers and step.markers[1] then
        local st = require('nvim-mcp.explainer.state')
        st.open_and_highlight(step.markers[1])
      end
    end
  end, opts)

  return M.bufnr
end

--- Show the panel
---@param data {title: string, step_index: integer, total_steps: integer, step: Step}
function M.show(data)
  local config = require('nvim-mcp.config')
  local panel_config = config.options.explainer.panel
  local bufnr = get_or_create_buf()

  -- Create window if needed
  if not M.winnr or not vim.api.nvim_win_is_valid(M.winnr) then
    if panel_config.position == 'float' then
      local width = panel_config.width
      local height = math.floor(vim.o.lines * 0.6)
      M.winnr = vim.api.nvim_open_win(bufnr, false, {
        relative = 'editor',
        width = width,
        height = height,
        col = vim.o.columns - width - 2,
        row = 2,
        style = 'minimal',
        border = panel_config.border,
        title = ' ' .. data.title .. ' ',
        title_pos = 'center',
      })
    else
      local cmd = panel_config.position == 'left' and 'topleft' or 'botright'
      vim.cmd(cmd .. ' vertical ' .. panel_config.width .. 'split')
      M.winnr = vim.api.nvim_get_current_win()
      vim.api.nvim_win_set_buf(M.winnr, bufnr)
      -- Return focus to previous window
      vim.cmd('wincmd p')
    end

    vim.wo[M.winnr].wrap = true
    vim.wo[M.winnr].linebreak = true
    vim.wo[M.winnr].number = false
    vim.wo[M.winnr].relativenumber = false
    vim.wo[M.winnr].signcolumn = 'no'
    vim.wo[M.winnr].foldcolumn = '0'
  end

  -- Render content
  M.render(data)
end

--- Render panel content
---@param data {title: string, step_index: integer, total_steps: integer, step: Step}
function M.render(data)
  if not M.bufnr then return end

  local lines = {}

  -- Header
  table.insert(lines, '# ' .. data.title)
  table.insert(lines, '')
  table.insert(lines, string.format('**Step %d of %d**', data.step_index, data.total_steps))
  table.insert(lines, '')
  table.insert(lines, '---')
  table.insert(lines, '')

  -- Step title
  table.insert(lines, '## ' .. data.step.title)
  table.insert(lines, '')

  -- Step content
  for line in data.step.content:gmatch('[^\n]+') do
    table.insert(lines, line)
  end
  table.insert(lines, '')

  -- Markers
  if data.step.markers and #data.step.markers > 0 then
    table.insert(lines, '---')
    table.insert(lines, '')
    table.insert(lines, '**Locations:**')
    for _, marker in ipairs(data.step.markers) do
      local icon = marker.highlight_type == 'primary' and '*' or '-'
      table.insert(lines, string.format(
        '%s `%s:%d-%d`',
        icon, marker.file, marker.start_line, marker.end_line
      ))
    end
    table.insert(lines, '')
  end

  -- Footer
  table.insert(lines, '---')
  table.insert(lines, '*[h/Left] Prev  [l/Right] Next  [Enter] Jump  [q] Close*')

  vim.bo[M.bufnr].modifiable = true
  vim.api.nvim_buf_set_lines(M.bufnr, 0, -1, false, lines)
  vim.bo[M.bufnr].modifiable = false
end

--- Close the panel
function M.close()
  if M.winnr and vim.api.nvim_win_is_valid(M.winnr) then
    vim.api.nvim_win_close(M.winnr, true)
  end
  M.winnr = nil
end

return M
```

### Highlights Module

```lua
-- lua/nvim-mcp/explainer/ui/highlights.lua
local M = {}

local ns = vim.api.nvim_create_namespace('nvim-mcp-explainer')

-- Highlight groups
local hl_groups = {
  primary = 'NvimMcpExplainerPrimary',
  secondary = 'NvimMcpExplainerSecondary',
  context = 'NvimMcpExplainerContext',
}

--- Setup highlight groups
local function setup_highlights()
  -- Only setup once
  if vim.g.nvim_mcp_explainer_hl_setup then return end
  vim.g.nvim_mcp_explainer_hl_setup = true

  vim.api.nvim_set_hl(0, 'NvimMcpExplainerPrimary', {
    bg = '#3a3a00',
    default = true,
  })
  vim.api.nvim_set_hl(0, 'NvimMcpExplainerSecondary', {
    bg = '#2a2a2a',
    default = true,
  })
  vim.api.nvim_set_hl(0, 'NvimMcpExplainerContext', {
    bg = '#1a1a1a',
    default = true,
  })
end

--- Apply highlight to a buffer region
---@param bufnr integer
---@param marker Marker
function M.apply(bufnr, marker)
  setup_highlights()

  local hl_group = hl_groups[marker.highlight_type] or hl_groups.primary

  for line = marker.start_line, marker.end_line do
    vim.api.nvim_buf_add_highlight(
      bufnr,
      ns,
      hl_group,
      line - 1, -- 0-indexed
      0,
      -1
    )
  end
end

--- Clear highlights from a buffer
---@param bufnr integer
function M.clear(bufnr)
  vim.api.nvim_buf_clear_namespace(bufnr, ns, 0, -1)
end

--- Clear all highlights from all buffers
function M.clear_all()
  for _, bufnr in ipairs(vim.api.nvim_list_bufs()) do
    if vim.api.nvim_buf_is_valid(bufnr) then
      M.clear(bufnr)
    end
  end
end

return M
```

### UI Coordinator

```lua
-- lua/nvim-mcp/explainer/ui/init.lua
local M = {}

--- Show the explanation UI
---@param data table
function M.show(data)
  local panel = require('nvim-mcp.explainer.ui.panel')
  panel.show(data)
end

--- Close all UI elements
function M.close()
  local panel = require('nvim-mcp.explainer.ui.panel')
  panel.close()
end

return M
```

## Workflow

```
┌─────────────────────────────────────────────────────────────────┐
│                        MODEL WORKFLOW                           │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  1. User: "Explain how auth works"                              │
│                    │                                            │
│                    ▼                                            │
│  2. Model analyzes code, generates explanation JSON             │
│                    │                                            │
│                    ▼                                            │
│  3. explanation_create(json) ──► MCP validates                  │
│                    │              │                             │
│                    │    ◄─────────┘ (feedback if invalid)       │
│                    ▼                                            │
│  4. MCP stores in .nvim/explanations/auth-flow.json             │
│                    │                                            │
│                    ▼                                            │
│  5. explanation_play("auth-flow") ──► Opens UI in nvim          │
│                                                                 │
├─────────────────────────────────────────────────────────────────┤
│                     LATER INTERACTION                           │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  User: "What was step 3 about again?"                           │
│                    │                                            │
│                    ▼                                            │
│  Model: explanation_get("auth-flow", step=3)                    │
│                    │                                            │
│                    ▼                                            │
│  Model reads step content, explains to user                     │
│  Model: explanation_play("auth-flow", step=3) ──► UI jumps      │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

## MCP Tools

| Tool | Parameters | Returns | Purpose |
|------|------------|---------|---------|
| `explanation_create` | `{explanation: json}` | `{success, errors[]}` | Validate & store explanation |
| `explanation_list` | `{}` | `[{id, title, description, step_count}]` | List all explanations |
| `explanation_get` | `{id, step?}` | Explanation or Step content | Get full or specific step |
| `explanation_play` | `{id, step?}` | `{success}` | Open UI at step (default: 1) |
| `explanation_step` | `{direction: "next"\|"prev"}` | `{success, step}` | Navigate within explanation |
| `explanation_stop` | `{}` | `{success}` | Close UI |

### Tool Implementations (Rust → Lua)

```lua
-- explanation_create: Validate and store
local function create(params)
  local explanation = params.explanation
  local errors = {}

  -- Validate required fields
  if not explanation.id then table.insert(errors, "missing 'id'") end
  if not explanation.title then table.insert(errors, "missing 'title'") end
  if not explanation.steps or #explanation.steps == 0 then
    table.insert(errors, "missing 'steps' or empty")
  end

  -- Validate steps
  for i, step in ipairs(explanation.steps or {}) do
    if not step.title then table.insert(errors, "step " .. i .. ": missing 'title'") end
    if not step.content then table.insert(errors, "step " .. i .. ": missing 'content'") end
  end

  if #errors > 0 then
    return { success = false, errors = errors }
  end

  local loader = require('nvim-mcp.explainer.loader')
  local ok, err = loader.save(explanation)
  if not ok then
    return { success = false, errors = { err } }
  end

  return { success = true, id = explanation.id, step_count = #explanation.steps }
end

-- explanation_get: Get full explanation or specific step
local function get(params)
  local loader = require('nvim-mcp.explainer.loader')
  local explanation, err = loader.load(params.id)
  if not explanation then
    return { error = err }
  end

  if params.step then
    local step = explanation.steps[params.step]
    if not step then
      return { error = "step " .. params.step .. " not found" }
    end
    return {
      id = explanation.id,
      title = explanation.title,
      step_index = params.step,
      total_steps = #explanation.steps,
      step = step
    }
  end

  return explanation
end

-- explanation_play: Open UI at step
local function play(params)
  return require('nvim-mcp').explainer.play(params.id, params.step)
end

-- explanation_step: Navigate
local function step(params)
  local explainer = require('nvim-mcp').explainer
  if params.direction == 'next' then
    return explainer.next()
  else
    return explainer.prev()
  end
end

-- explanation_stop: Close UI
local function stop()
  return require('nvim-mcp').explainer.stop()
end
```

## User Workflow

1. **AI generates explanation**:
   ```
   User: "Explain how authentication works in this project"
   AI: [Analyzes code, creates explanation via MCP tool]
   AI: "Created 'auth-flow' with 5 steps. Run :NvimMcp play auth-flow"
   ```

2. **User replays**:
   ```vim
   :NvimMcp play auth-flow
   ```

3. **Navigation**:
   - `l` or `Right` - Next step
   - `h` or `Left` - Previous step
   - `Enter` - Jump to primary marker
   - `q` - Close

## Configuration

```lua
require('nvim-mcp').setup({
  explainer = {
    explanations_dir = '.explanations',
    auto_open_files = true,
    panel = {
      position = 'right',  -- 'left', 'right', 'float'
      width = 50,
      border = 'rounded',
    },
    highlights = {
      primary = 'NvimMcpExplainerPrimary',
      secondary = 'NvimMcpExplainerSecondary',
      context = 'NvimMcpExplainerContext',
    },
  },
})
```

## Implementation Plan

1. [ ] Create `explainer/loader.lua` - JSON parsing and validation
2. [ ] Create `explainer/state.lua` - State machine
3. [ ] Create `explainer/ui/panel.lua` - Panel rendering
4. [ ] Create `explainer/ui/highlights.lua` - Extmarks
5. [ ] Create `explainer/init.lua` - Public API
6. [ ] Add MCP tools in Rust (`explanation_*`)
7. [ ] Add Telescope picker for explanation selection
8. [ ] Write vimdoc documentation

## References

- [DES-000: Plugin Architecture](./000-plugin-architecture.md)
- [nvim-dap-ui](https://github.com/rcarriga/nvim-dap-ui) - Panel layout patterns
- [telescope.nvim](https://github.com/nvim-telescope/telescope.nvim) - Picker integration
