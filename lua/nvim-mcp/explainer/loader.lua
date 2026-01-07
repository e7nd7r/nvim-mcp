-- nvim-mcp/explainer/loader.lua
-- JSON loading, parsing, validation, and saving for explanations

local M = {}

---@class Explanation
---@field id string
---@field title string
---@field description string|nil
---@field created string|nil
---@field author string|nil
---@field tags string[]|nil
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

--- Validate an explanation structure
---@param explanation table
---@return boolean valid, string[]|nil errors
function M.validate(explanation)
  local errors = {}

  -- Validate required fields
  if not explanation.id then
    table.insert(errors, "missing 'id'")
  elseif type(explanation.id) ~= 'string' or not explanation.id:match('^[a-z0-9-]+$') then
    table.insert(errors, "'id' must be kebab-case (lowercase letters, numbers, hyphens)")
  end

  if not explanation.title then
    table.insert(errors, "missing 'title'")
  end

  if not explanation.steps or type(explanation.steps) ~= 'table' or #explanation.steps == 0 then
    table.insert(errors, "missing 'steps' or empty")
  else
    -- Validate each step
    for i, step in ipairs(explanation.steps) do
      if not step.id then
        table.insert(errors, string.format('step %d: missing id', i))
      end
      if not step.title then
        table.insert(errors, string.format('step %d: missing title', i))
      end
      if not step.content then
        table.insert(errors, string.format('step %d: missing content', i))
      end

      -- Validate markers
      if step.markers then
        for j, marker in ipairs(step.markers) do
          if not marker.file then
            table.insert(errors, string.format('step %d, marker %d: missing file', i, j))
          end
          if not marker.start_line or type(marker.start_line) ~= 'number' then
            table.insert(errors, string.format('step %d, marker %d: missing or invalid start_line', i, j))
          end
          if not marker.end_line or type(marker.end_line) ~= 'number' then
            table.insert(errors, string.format('step %d, marker %d: missing or invalid end_line', i, j))
          end
          if marker.highlight_type and not vim.tbl_contains({ 'primary', 'secondary', 'context' }, marker.highlight_type) then
            table.insert(errors, string.format('step %d, marker %d: invalid highlight_type', i, j))
          end
        end
      end
    end
  end

  if #errors > 0 then
    return false, errors
  end

  return true, nil
end

--- Save an explanation
---@param explanation Explanation
---@return boolean success, string|nil error
function M.save(explanation)
  -- Validate first
  local valid, errors = M.validate(explanation)
  if not valid then
    return false, 'Validation failed: ' .. table.concat(errors, ', ')
  end

  local dir = get_dir()

  -- Create directory if needed
  if vim.fn.isdirectory(dir) == 0 then
    vim.fn.mkdir(dir, 'p')
  end

  local filepath = dir .. '/' .. explanation.id .. '.json'
  local json = vim.json.encode(explanation)

  -- Pretty print with jq if available
  local ok, pretty = pcall(function()
    return vim.fn.system({ 'jq', '.' }, json)
  end)

  local content = (ok and vim.v.shell_error == 0) and pretty or json
  local write_ok = pcall(vim.fn.writefile, vim.split(content, '\n'), filepath)

  if not write_ok then
    return false, 'Failed to write file: ' .. filepath
  end

  return true, nil
end

--- Delete an explanation
---@param id string
---@return boolean success, string|nil error
function M.delete(id)
  local dir = get_dir()
  local filepath = dir .. '/' .. id .. '.json'

  if vim.fn.filereadable(filepath) == 0 then
    return false, 'Explanation not found: ' .. id
  end

  local ok = vim.fn.delete(filepath) == 0
  if not ok then
    return false, 'Failed to delete: ' .. filepath
  end

  return true, nil
end

return M
