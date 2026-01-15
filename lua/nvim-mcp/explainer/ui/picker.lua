-- nvim-mcp/explainer/ui/picker.lua
-- Floating picker for selecting explanations

local M = {}

---@type integer|nil
M.bufnr = nil
---@type integer|nil
M.winnr = nil
---@type ExplanationMeta[]
M.items = {}
---@type integer
M.selected = 1

--- Show the picker with available explanations
---@param explanations ExplanationMeta[]
---@param on_select fun(exp: ExplanationMeta)|nil
function M.show(explanations, on_select)
  if #explanations == 0 then
    vim.notify('No explanations found', vim.log.levels.INFO)
    return
  end

  M.items = explanations
  M.selected = 1
  M.on_select = on_select or function(exp)
    require('nvim-mcp').explainer.play(exp.id)
  end

  -- Create buffer
  M.bufnr = vim.api.nvim_create_buf(false, true)
  vim.bo[M.bufnr].buftype = 'nofile'
  vim.bo[M.bufnr].bufhidden = 'wipe'
  vim.bo[M.bufnr].swapfile = false

  -- Calculate dimensions
  local max_width = 60
  local width = math.min(max_width, vim.o.columns - 10)
  local height = math.min(#explanations + 4, math.floor(vim.o.lines * 0.6))

  -- Center the window
  local row = math.floor((vim.o.lines - height) / 2)
  local col = math.floor((vim.o.columns - width) / 2)

  -- Create floating window
  M.winnr = vim.api.nvim_open_win(M.bufnr, true, {
    relative = 'editor',
    width = width,
    height = height,
    row = row,
    col = col,
    style = 'minimal',
    border = 'rounded',
    title = '  Select Explanation ',
    title_pos = 'center',
  })

  -- Window options
  vim.wo[M.winnr].cursorline = true
  vim.wo[M.winnr].number = false
  vim.wo[M.winnr].relativenumber = false
  vim.wo[M.winnr].signcolumn = 'no'
  vim.wo[M.winnr].wrap = false

  -- Render content
  M.render()

  -- Set up keymaps
  local opts = { buffer = M.bufnr, silent = true, nowait = true }

  vim.keymap.set('n', 'j', function()
    M.move_selection(1)
  end, opts)

  vim.keymap.set('n', 'k', function()
    M.move_selection(-1)
  end, opts)

  vim.keymap.set('n', '<Down>', function()
    M.move_selection(1)
  end, opts)

  vim.keymap.set('n', '<Up>', function()
    M.move_selection(-1)
  end, opts)

  vim.keymap.set('n', '<CR>', function()
    M.select_current()
  end, opts)

  vim.keymap.set('n', '<Esc>', function()
    M.close()
  end, opts)

  vim.keymap.set('n', 'q', function()
    M.close()
  end, opts)

  -- Number shortcuts
  for i = 1, 9 do
    vim.keymap.set('n', tostring(i), function()
      if i <= #M.items then
        M.selected = i
        M.select_current()
      end
    end, opts)
  end

  -- Close on buffer leave
  vim.api.nvim_create_autocmd('BufLeave', {
    buffer = M.bufnr,
    once = true,
    callback = function()
      M.close()
    end,
  })
end

--- Render the picker content
function M.render()
  if not M.bufnr or not vim.api.nvim_buf_is_valid(M.bufnr) then
    return
  end

  local lines = {}
  local hl_regions = {}

  -- Header
  table.insert(lines, '')

  -- Items
  for i, exp in ipairs(M.items) do
    local prefix = i == M.selected and ' ' or '  '
    local num = string.format('%d.', i)
    local title = exp.title or exp.id
    local steps = string.format('(%d steps)', exp.step_count)

    local line = string.format('%s%s %s %s', prefix, num, title, steps)

    -- Truncate if too long
    local max_len = 56
    if #line > max_len then
      line = line:sub(1, max_len - 1) .. '…'
    end

    table.insert(lines, line)

    -- Track highlight regions
    if i == M.selected then
      table.insert(hl_regions, { line = #lines, hl = 'CursorLine' })
    end
  end

  -- Footer
  table.insert(lines, '')
  table.insert(lines, ' [j/k] Navigate  [Enter] Select  [q/Esc] Close')

  vim.bo[M.bufnr].modifiable = true
  vim.api.nvim_buf_set_lines(M.bufnr, 0, -1, false, lines)
  vim.bo[M.bufnr].modifiable = false

  -- Position cursor on selected item
  if M.winnr and vim.api.nvim_win_is_valid(M.winnr) then
    vim.api.nvim_win_set_cursor(M.winnr, { M.selected + 1, 0 })
  end
end

--- Move selection up or down
---@param delta integer
function M.move_selection(delta)
  local new_sel = M.selected + delta
  if new_sel >= 1 and new_sel <= #M.items then
    M.selected = new_sel
    M.render()
  end
end

--- Select the current item
function M.select_current()
  local item = M.items[M.selected]
  local on_select = M.on_select -- Save reference before close clears state
  if item and on_select then
    M.close()
    -- Defer on_select to ensure picker window/buffer cleanup is complete
    -- before creating new layout splits
    vim.schedule(function()
      on_select(item)
    end)
  end
end

--- Close the picker
function M.close()
  if M.winnr and vim.api.nvim_win_is_valid(M.winnr) then
    vim.api.nvim_win_close(M.winnr, true)
  end
  M.winnr = nil
  M.bufnr = nil
  M.items = {}
  M.selected = 1
end

return M
