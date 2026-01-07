-- nvim-mcp/explainer/ui/panel.lua
-- Panel rendering with markdown content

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
    local explainer = require('nvim-mcp').explainer
    local state_info = explainer.state()
    if state_info.active and explainer.current then
      local state = require('nvim-mcp.explainer.state')
      state.jump_to_marker(explainer.current, state_info.step)
    end
  end, opts)

  -- Number keys for direct step navigation
  for i = 1, 9 do
    vim.keymap.set('n', tostring(i), function()
      require('nvim-mcp').explainer.goto_step(i)
    end, opts)
  end

  return M.bufnr
end

--- Show the panel
---@param data {title: string, step_index: integer, total_steps: integer, step: Step, steps: Step[]}
function M.show(data)
  local config = require('nvim-mcp.config')
  local panel_config = config.options.explainer.panel
  local bufnr = get_or_create_buf()

  -- Create window if needed
  if not M.winnr or not vim.api.nvim_win_is_valid(M.winnr) then
    -- Save current window to return to
    local current_win = vim.api.nvim_get_current_win()

    if panel_config.position == 'float' then
      local width = panel_config.width or 60
      local height = math.floor(vim.o.lines * 0.4)
      M.winnr = vim.api.nvim_open_win(bufnr, false, {
        relative = 'editor',
        width = width,
        height = height,
        col = vim.o.columns - width - 2,
        row = vim.o.lines - height - 4,
        style = 'minimal',
        border = panel_config.border or 'rounded',
        title = ' ' .. data.title .. ' ',
        title_pos = 'center',
      })
    elseif panel_config.position == 'bottom' then
      vim.cmd('botright ' .. (panel_config.height or 15) .. 'split')
      M.winnr = vim.api.nvim_get_current_win()
      vim.api.nvim_win_set_buf(M.winnr, bufnr)
    else
      -- left or right (default: right)
      local cmd = panel_config.position == 'left' and 'topleft' or 'botright'
      vim.cmd(cmd .. ' vertical ' .. (panel_config.width or 50) .. 'split')
      M.winnr = vim.api.nvim_get_current_win()
      vim.api.nvim_win_set_buf(M.winnr, bufnr)
    end

    -- Window options
    vim.wo[M.winnr].wrap = true
    vim.wo[M.winnr].linebreak = true
    vim.wo[M.winnr].number = false
    vim.wo[M.winnr].relativenumber = false
    vim.wo[M.winnr].signcolumn = 'no'
    vim.wo[M.winnr].foldcolumn = '0'
    vim.wo[M.winnr].cursorline = false
    vim.wo[M.winnr].spell = false
    vim.wo[M.winnr].list = false

    -- Return focus to original window
    vim.api.nvim_set_current_win(current_win)
  end

  -- Render content
  M.render(data)
end

--- Render panel content
---@param data {title: string, step_index: integer, total_steps: integer, step: Step, steps: Step[]}
function M.render(data)
  if not M.bufnr then
    return
  end

  local lines = {}

  -- Header with progress
  table.insert(lines, '# ' .. data.title)
  table.insert(lines, '')

  -- Step progress indicators
  local progress = {}
  for i, step in ipairs(data.steps) do
    local icon
    if i < data.step_index then
      icon = '' -- done
    elseif i == data.step_index then
      icon = '' -- current
    else
      icon = '' -- pending
    end
    table.insert(progress, string.format('%s %d', icon, i))
  end
  table.insert(lines, table.concat(progress, '  '))
  table.insert(lines, '')
  table.insert(lines, string.format('**Step %d of %d**', data.step_index, data.total_steps))
  table.insert(lines, '')
  table.insert(lines, '---')
  table.insert(lines, '')

  -- Step title
  table.insert(lines, '## ' .. data.step.title)
  table.insert(lines, '')

  -- Step content (may contain markdown, mermaid, etc.)
  local content = data.step.content or ''
  content = M.process_mermaid(content)
  for line in content:gmatch('[^\n]*') do
    table.insert(lines, line)
  end
  table.insert(lines, '')

  -- Markers section
  if data.step.markers and #data.step.markers > 0 then
    table.insert(lines, '---')
    table.insert(lines, '')
    table.insert(lines, '**Locations:**')
    table.insert(lines, '')
    for _, marker in ipairs(data.step.markers) do
      local icon = marker.highlight_type == 'primary' and '' or ''
      table.insert(
        lines,
        string.format('%s `%s:%d-%d`', icon, marker.file, marker.start_line, marker.end_line)
      )
    end
    table.insert(lines, '')
  end

  -- Footer with keybindings
  table.insert(lines, '---')
  table.insert(lines, '')
  table.insert(lines, '*`h`/`←` Prev  `l`/`→` Next  `Enter` Jump  `1-9` Go to  `q` Close*')

  vim.bo[M.bufnr].modifiable = true
  vim.api.nvim_buf_set_lines(M.bufnr, 0, -1, false, lines)
  vim.bo[M.bufnr].modifiable = false

  -- Scroll to top
  if M.winnr and vim.api.nvim_win_is_valid(M.winnr) then
    vim.api.nvim_win_set_cursor(M.winnr, { 1, 0 })
  end
end

--- Process mermaid code blocks (convert to ASCII if CLI available)
---@param content string
---@return string
function M.process_mermaid(content)
  -- Check if mermaid-ascii is available
  local mermaid_cli = vim.fn.exepath('mermaid-ascii')
  if mermaid_cli == '' then
    return content
  end

  -- Find and replace mermaid code blocks
  return content:gsub('```mermaid\n(.-)```', function(mermaid_code)
    local result = vim.fn.system({ 'mermaid-ascii' }, mermaid_code)
    if vim.v.shell_error == 0 then
      return '```\n' .. result .. '```'
    else
      -- Fallback to original
      return '```mermaid\n' .. mermaid_code .. '```'
    end
  end)
end

--- Close the panel
function M.close()
  if M.winnr and vim.api.nvim_win_is_valid(M.winnr) then
    vim.api.nvim_win_close(M.winnr, true)
  end
  M.winnr = nil
end

--- Check if panel is open
---@return boolean
function M.is_open()
  return M.winnr ~= nil and vim.api.nvim_win_is_valid(M.winnr)
end

return M
