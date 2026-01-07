-- nvim-mcp/explainer/state.lua
-- Playback state machine: file opening, highlighting

local M = {}

--- Apply a step (open panel, highlight code)
---@param explanation Explanation
---@param step_index integer
function M.apply_step(explanation, step_index)
  local step = explanation.steps[step_index]
  if not step then
    return
  end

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
    steps = explanation.steps,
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

  -- Check if file exists
  if vim.fn.filereadable(filepath) == 0 then
    vim.notify('Explainer: File not found: ' .. marker.file, vim.log.levels.WARN)
    return
  end

  -- Find a non-panel window to use
  local target_win = nil
  local wins = vim.api.nvim_list_wins()
  for _, win in ipairs(wins) do
    local buf = vim.api.nvim_win_get_buf(win)
    local bufname = vim.api.nvim_buf_get_name(buf)
    -- Skip panel windows (our special buffers)
    if not bufname:match('nvim%-mcp://') then
      target_win = win
      break
    end
  end

  if target_win then
    vim.api.nvim_set_current_win(target_win)
  end

  -- Open file
  vim.cmd('edit ' .. vim.fn.fnameescape(filepath))

  -- Apply highlight
  local bufnr = vim.api.nvim_get_current_buf()
  highlights.apply(bufnr, marker)

  -- Center on highlighted region
  local line = math.min(marker.start_line, vim.api.nvim_buf_line_count(bufnr))
  vim.api.nvim_win_set_cursor(0, { line, 0 })
  vim.cmd('normal! zz')
end

--- Jump to primary marker of current step
---@param explanation Explanation
---@param step_index integer
function M.jump_to_marker(explanation, step_index)
  local step = explanation.steps[step_index]
  if not step or not step.markers or #step.markers == 0 then
    return
  end

  -- Find primary marker, or use first
  local target = step.markers[1]
  for _, marker in ipairs(step.markers) do
    if marker.highlight_type == 'primary' then
      target = marker
      break
    end
  end

  M.open_and_highlight(target)
end

return M
