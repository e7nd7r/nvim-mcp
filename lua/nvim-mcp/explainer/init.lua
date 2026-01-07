-- nvim-mcp/explainer/init.lua
-- Public API for the explainer module

local M = {}

---@type Explanation|nil Currently loaded explanation
M.current = nil

---@type integer Current step (1-indexed)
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

  local target_step = step or 1
  if target_step < 1 or target_step > #explanation.steps then
    target_step = 1
  end

  M.goto_step(target_step)
  return true
end

--- Stop current explanation
function M.stop()
  if not M.current then
    return
  end

  local ui = require('nvim-mcp.explainer.ui')
  ui.close()

  local highlights = require('nvim-mcp.explainer.ui.highlights')
  highlights.clear_all()

  M.current = nil
  M.step_index = 0

  vim.notify('Explainer stopped', vim.log.levels.INFO)
end

--- Go to next step
---@return boolean success
function M.next()
  if not M.current then
    return false
  end
  return M.goto_step(M.step_index + 1)
end

--- Go to previous step
---@return boolean success
function M.prev()
  if not M.current then
    return false
  end
  return M.goto_step(M.step_index - 1)
end

--- Go to specific step
---@param step integer Step number (1-indexed)
---@return boolean success
function M.goto_step(step)
  if not M.current then
    vim.notify('Explainer: No explanation loaded', vim.log.levels.WARN)
    return false
  end

  if step < 1 or step > #M.current.steps then
    vim.notify(
      string.format('Explainer: Step %d out of range (1-%d)', step, #M.current.steps),
      vim.log.levels.WARN
    )
    return false
  end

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

--- Create and save a new explanation
---@param explanation Explanation
---@return boolean success, string[]|nil errors
function M.create(explanation)
  local loader = require('nvim-mcp.explainer.loader')

  -- Validate
  local valid, errors = loader.validate(explanation)
  if not valid then
    return false, errors
  end

  -- Add metadata if missing
  if not explanation.created then
    explanation.created = os.date('!%Y-%m-%dT%H:%M:%SZ')
  end

  -- Save
  local ok, err = loader.save(explanation)
  if not ok then
    return false, { err }
  end

  return true, nil
end

--- Get an explanation (full or specific step)
---@param id string Explanation ID
---@param step? integer Optional step number
---@return table|nil result, string|nil error
function M.get(id, step)
  local loader = require('nvim-mcp.explainer.loader')
  local explanation, err = loader.load(id)

  if not explanation then
    return nil, err
  end

  if step then
    local step_data = explanation.steps[step]
    if not step_data then
      return nil, 'Step ' .. step .. ' not found'
    end
    return {
      id = explanation.id,
      title = explanation.title,
      step_index = step,
      total_steps = #explanation.steps,
      step = step_data,
    }, nil
  end

  return explanation, nil
end

--- Delete an explanation
---@param id string Explanation ID
---@return boolean success, string|nil error
function M.delete(id)
  local loader = require('nvim-mcp.explainer.loader')
  return loader.delete(id)
end

return M
