-- nvim-mcp/explainer/ui/layout.lua
-- nui.nvim-based layout using splits for the explainer UI
--
-- Layout structure:
-- ┌─────────────────────────────────┬──────────────────────┐
-- │                                 │  Explanation         │
-- │  Code Window (existing)         │  ────────────────────│
-- │                                 │  ## Step Title       │
-- │  [highlighted code region]      │  Content here...     │
-- │                                 │  📍 file:10-20       │
-- │                                 │                      │
-- ├─────────────────────────────────┴──────────────────────┤
-- │  Steps                                        1/3      │
-- │  ● 1. Entry Point  ○ 2. Verify  ○ 3. Session          │
-- │  [h] Prev  [l] Next  [Enter] Jump  [q] Close          │
-- └────────────────────────────────────────────────────────┘

local M = {}

---@type table|nil Explanation split (right/vertical)
M.explanation_split = nil

---@type table|nil Steps split (bottom)
M.steps_split = nil

---@type table Current data for rendering
M.current_data = nil

---@type integer|nil Window ID we split from (to restore focus)
M.origin_win = nil

local ok_split, Split = pcall(require, 'nui.split')
local ok_menu, Menu = pcall(require, 'nui.menu')
local ok_line, NuiLine = pcall(require, 'nui.line')
local ok_text, NuiText = pcall(require, 'nui.text')

if not ok_split or not ok_menu or not ok_line or not ok_text then
  vim.notify('nvim-mcp: nui.nvim required for explainer UI', vim.log.levels.ERROR)
  return M
end

--- Setup keymaps on a split buffer
---@param split table
local function setup_keymaps(split)
  local opts = { noremap = true, silent = true }

  split:map('n', 'q', function()
    require('nvim-mcp').explainer.stop()
  end, opts)

  split:map('n', '<Esc>', function()
    require('nvim-mcp').explainer.stop()
  end, opts)

  split:map('n', '<Tab>', function()
    require('nvim-mcp').explainer.next()
  end, opts)

  split:map('n', '<S-Tab>', function()
    require('nvim-mcp').explainer.prev()
  end, opts)

  split:map('n', '<CR>', function()
    local explainer = require('nvim-mcp').explainer
    local state_info = explainer.state()
    if state_info.active and explainer.current then
      local state = require('nvim-mcp.explainer.state')
      state.jump_to_marker(explainer.current, state_info.step)
    end
  end, opts)

  -- Number keys for direct step navigation
  for i = 1, 9 do
    split:map('n', tostring(i), function()
      require('nvim-mcp').explainer.goto_step(i)
    end, opts)
  end
end

--- Render the explanation panel (right/vertical)
---@param data {title: string, step_index: integer, total_steps: integer, step: Step, steps: Step[]}
local function render_explanation(data)
  if not M.explanation_split or not M.explanation_split.bufnr then
    return
  end

  local bufnr = M.explanation_split.bufnr
  if not vim.api.nvim_buf_is_valid(bufnr) then
    return
  end
  local ns = vim.api.nvim_create_namespace('nvim-mcp-explanation')

  vim.bo[bufnr].modifiable = true
  vim.api.nvim_buf_clear_namespace(bufnr, ns, 0, -1)

  local lines = {}
  local nui_lines = {} -- Store NuiLine objects with their line indices

  -- Top margin
  table.insert(lines, '')

  -- Header: Title + Step counter
  local header = NuiLine()
  header:append(' ' .. data.title .. ' ', 'Title')
  header:append(string.rep(' ', 5))
  header:append(string.format('Step %d/%d', data.step_index, data.total_steps), 'Comment')
  table.insert(lines, header:content())
  table.insert(nui_lines, { line = header, idx = #lines })

  -- Separator
  local sep = NuiLine()
  sep:append(' ' .. string.rep('─', 40), 'NonText')
  table.insert(lines, sep:content())
  table.insert(nui_lines, { line = sep, idx = #lines })

  -- Empty line
  table.insert(lines, '')

  -- Step title
  local title_line = NuiLine()
  title_line:append(' ## ' .. data.step.title, '@markup.heading')
  table.insert(lines, title_line:content())
  table.insert(nui_lines, { line = title_line, idx = #lines })

  -- Empty line
  table.insert(lines, '')

  -- Step content (markdown)
  local content = data.step.content or ''
  local panel = require('nvim-mcp.explainer.ui.panel')
  if panel.process_mermaid then
    content = panel.process_mermaid(content)
  end
  for line in content:gmatch('[^\n]*') do
    table.insert(lines, ' ' .. line)
  end

  -- Empty line
  table.insert(lines, '')

  -- Markers section
  if data.step.markers and #data.step.markers > 0 then
    local marker_sep = NuiLine()
    marker_sep:append(' ' .. string.rep('─', 40), 'NonText')
    table.insert(lines, marker_sep:content())
    table.insert(nui_lines, { line = marker_sep, idx = #lines })

    table.insert(lines, '')

    for _, marker in ipairs(data.step.markers) do
      local marker_line = NuiLine()
      local icon = marker.highlight_type == 'primary' and '' or ''
      local hl = marker.highlight_type == 'primary' and 'DiagnosticInfo' or 'Comment'
      marker_line:append(' ' .. icon .. ' ', hl)
      marker_line:append(string.format('%s:%d-%d', marker.file, marker.start_line, marker.end_line), 'String')
      table.insert(lines, marker_line:content())
      table.insert(nui_lines, { line = marker_line, idx = #lines })
    end
  end

  -- Set all lines first
  vim.api.nvim_buf_set_lines(bufnr, 0, -1, false, lines)

  -- Then apply highlights
  for _, item in ipairs(nui_lines) do
    item.line:highlight(bufnr, ns, item.idx)
  end

  vim.bo[bufnr].modifiable = false

  -- Manually trigger render-markdown for this buffer (since it may not be focused)
  -- We need to briefly focus the window for render-markdown to work
  vim.schedule(function()
    if not M.explanation_split or not M.explanation_split.winid then
      return
    end
    local current_win = vim.api.nvim_get_current_win()
    local exp_win = M.explanation_split.winid
    if vim.api.nvim_win_is_valid(exp_win) then
      -- Briefly focus explanation window
      vim.api.nvim_set_current_win(exp_win)
      -- Return focus immediately
      vim.schedule(function()
        if vim.api.nvim_win_is_valid(current_win) then
          vim.api.nvim_set_current_win(current_win)
        end
        -- Disable render-markdown's anti-conceal for this buffer
        vim.schedule(function()
          pcall(function()
            local state = require('render-markdown.state')
            local config = state.get(bufnr)
            if config and config.anti_conceal then
              config.anti_conceal.enabled = false
            end
          end)
        end)
      end)
    end
  end)
end

--- Track line to step mapping for menu navigation
M.step_line_map = {}

--- Setup menu keymaps on the steps split
---@param split table
local function setup_steps_menu_keymaps(split)
  local opts = { noremap = true, silent = true }

  -- Close
  split:map('n', 'q', function()
    require('nvim-mcp').explainer.stop()
  end, opts)

  split:map('n', '<Esc>', function()
    require('nvim-mcp').explainer.stop()
  end, opts)

  -- Select current step with Enter
  split:map('n', '<CR>', function()
    local cursor = vim.api.nvim_win_get_cursor(split.winid)
    local line = cursor[1]
    local step_index = M.step_line_map[line]
    if step_index then
      require('nvim-mcp').explainer.goto_step(step_index)
    end
  end, opts)

  -- Number keys for direct step navigation
  for i = 1, 9 do
    split:map('n', tostring(i), function()
      require('nvim-mcp').explainer.goto_step(i)
    end, opts)
  end
end

--- Render the steps panel as a menu (bottom split)
---@param data {title: string, step_index: integer, total_steps: integer, step: Step, steps: Step[]}
local function render_steps(data)
  if not M.steps_split or not M.steps_split.bufnr then
    return
  end

  local bufnr = M.steps_split.bufnr
  if not vim.api.nvim_buf_is_valid(bufnr) then
    return
  end

  vim.bo[bufnr].modifiable = true

  local lines = {}
  M.step_line_map = {}

  -- Each step as a plain menu item
  for i, step in ipairs(data.steps) do
    local icon
    if i < data.step_index then
      icon = '✓'
    elseif i == data.step_index then
      icon = '●'
    else
      icon = '○'
    end

    local title = step.title or step.id
    table.insert(lines, string.format('  %s %d. %s', icon, i, title))
    M.step_line_map[#lines] = i
  end

  vim.api.nvim_buf_set_lines(bufnr, 0, -1, false, lines)
  vim.bo[bufnr].modifiable = false

  -- Position cursor on current step
  if M.steps_split.winid and vim.api.nvim_win_is_valid(M.steps_split.winid) then
    pcall(vim.api.nvim_win_set_cursor, M.steps_split.winid, { data.step_index, 0 })
  end
end

--- Show the layout
---@param data {title: string, step_index: integer, total_steps: integer, step: Step, steps: Step[]}
function M.show(data)
  M.current_data = data

  -- Create splits if needed
  if not M.explanation_split then
    -- Save origin window
    M.origin_win = vim.api.nvim_get_current_win()

    local config = require('nvim-mcp.config')
    local panel_config = config.options.explainer.panel
    local explanation_width = panel_config.width or 50
    local steps_height = math.min(#data.steps + 1, 15)

    -- Create explanation split (right/vertical)
    M.explanation_split = Split({
      relative = 'editor',
      position = 'right',
      size = explanation_width,
      buf_options = {
        modifiable = false,
        readonly = true,
        buftype = 'nofile',
        bufhidden = 'wipe',
        swapfile = false,
        filetype = 'markdown',
      },
      win_options = {
        number = false,
        relativenumber = false,
        signcolumn = 'no',
        foldcolumn = '0',
        foldenable = false,
        wrap = false,
        cursorline = false,
        concealcursor = 'nvic',
        conceallevel = 2,
        list = false,
        statuscolumn = '',
      },
    })
    M.explanation_split:mount()
    setup_keymaps(M.explanation_split)

    -- Disable indent-blankline for this buffer
    vim.b[M.explanation_split.bufnr].indent_blankline_enabled = false
    -- For ibl (indent-blankline v3)
    pcall(function()
      require('ibl').setup_buffer(M.explanation_split.bufnr, { enabled = false })
    end)

    -- Create steps split (bottom) with menu behavior
    M.steps_split = Split({
      relative = 'editor',
      position = 'bottom',
      size = steps_height,
      buf_options = {
        modifiable = false,
        readonly = true,
        buftype = 'nofile',
        bufhidden = 'wipe',
        swapfile = false,
      },
      win_options = {
        number = false,
        relativenumber = false,
        signcolumn = 'no',
        wrap = false,
        cursorline = true, -- Enable cursorline for menu selection
      },
    })
    M.steps_split:mount()
    setup_steps_menu_keymaps(M.steps_split)

    -- Return focus to origin window
    if M.origin_win and vim.api.nvim_win_is_valid(M.origin_win) then
      vim.api.nvim_set_current_win(M.origin_win)
    end
  end

  -- Render content
  render_explanation(data)
  render_steps(data)
end

--- Update the layout with new data
---@param data {title: string, step_index: integer, total_steps: integer, step: Step, steps: Step[]}
function M.update(data)
  M.current_data = data
  render_explanation(data)
  render_steps(data)
end

--- Close the layout
function M.close()
  if M.explanation_split then
    pcall(function() M.explanation_split:unmount() end)
    M.explanation_split = nil
  end
  if M.steps_split then
    pcall(function() M.steps_split:unmount() end)
    M.steps_split = nil
  end
  M.current_data = nil
  M.origin_win = nil
  M.step_line_map = {}
end

--- Check if layout is open
---@return boolean
function M.is_open()
  return M.explanation_split ~= nil or M.steps_split ~= nil
end

return M
