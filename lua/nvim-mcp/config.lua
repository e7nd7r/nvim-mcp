-- nvim-mcp: Configuration module
--
-- Manages plugin configuration with typed defaults and validation.

local M = {}

---@class NvimMcpConfig
---@field mcp NvimMcpMcpConfig
---@field explainer NvimMcpExplainerConfig

---@class NvimMcpMcpConfig
---@field nvim_dir string Directory for nvim files (default: ".nvim")
---@field socket_name string Socket filename (default: "nvim.sock")
---@field auto_start boolean Auto-start if .nvim/ exists (default: true)
---@field notify boolean Show notifications (default: true)

---@class NvimMcpExplainerConfig
---@field explanations_dir string Directory for explanations (default: ".nvim/explanations")
---@field auto_open_files boolean Auto-open files when stepping (default: true)
---@field panel NvimMcpExplainerPanelConfig
---@field keymaps NvimMcpExplainerKeymapsConfig|false Keymaps (false to disable)

---@class NvimMcpExplainerPanelConfig
---@field position "left"|"right"|"float" Panel position (default: "right")
---@field width number Panel width in columns (default: 50)
---@field border string Border style (default: "rounded")

---@class NvimMcpExplainerKeymapsConfig
---@field next string|false Keymap for next step (default: "]e")
---@field prev string|false Keymap for prev step (default: "[e")
---@field stop string|false Keymap to stop explainer (default: "<leader>ex")
---@field pick string|false Keymap to open picker (default: "<leader>ep")

---@type NvimMcpConfig
M.defaults = {
  mcp = {
    nvim_dir = '.nvim',
    socket_name = 'nvim.sock',
    auto_start = true,
    notify = true,
  },
  explainer = {
    explanations_dir = '.nvim/explanations',
    auto_open_files = true,
    panel = {
      position = 'right',
      width = 50,
      border = 'rounded',
    },
    keymaps = {
      next = ']e',
      prev = '[e',
      stop = '<leader>ex',
      pick = '<leader>ep',
    },
  },
}

---@type NvimMcpConfig
M.options = vim.deepcopy(M.defaults)

--- Validate configuration
---@param opts NvimMcpConfig
---@return boolean ok, string|nil error
local function validate(opts)
  local ok, err = pcall(vim.validate, {
    ['mcp'] = { opts.mcp, 'table' },
    ['mcp.nvim_dir'] = { opts.mcp.nvim_dir, 'string' },
    ['mcp.socket_name'] = { opts.mcp.socket_name, 'string' },
    ['mcp.auto_start'] = { opts.mcp.auto_start, 'boolean' },
    ['mcp.notify'] = { opts.mcp.notify, 'boolean' },
    ['explainer'] = { opts.explainer, 'table' },
    ['explainer.explanations_dir'] = { opts.explainer.explanations_dir, 'string' },
    ['explainer.auto_open_files'] = { opts.explainer.auto_open_files, 'boolean' },
    ['explainer.panel'] = { opts.explainer.panel, 'table' },
    ['explainer.panel.position'] = {
      opts.explainer.panel.position,
      function(v)
        return vim.tbl_contains({ 'left', 'right', 'float' }, v)
      end,
      'one of: left, right, float',
    },
    ['explainer.panel.width'] = { opts.explainer.panel.width, 'number' },
    ['explainer.panel.border'] = { opts.explainer.panel.border, 'string' },
  })

  if not ok then
    return false, err
  end
  return true, nil
end

--- Setup configuration with user overrides
---@param opts? NvimMcpConfig
---@return boolean ok, string|nil error
function M.setup(opts)
  M.options = vim.tbl_deep_extend('force', M.defaults, opts or {})

  local ok, err = validate(M.options)
  if not ok then
    vim.notify('nvim-mcp: Invalid configuration: ' .. (err or 'unknown'), vim.log.levels.ERROR)
    return false, err
  end

  return true, nil
end

--- Get a config value by path (e.g., "mcp.nvim_dir")
---@param path string Dot-separated path
---@return any
function M.get(path)
  local parts = vim.split(path, '.', { plain = true })
  local value = M.options

  for _, part in ipairs(parts) do
    if type(value) ~= 'table' then
      return nil
    end
    value = value[part]
  end

  return value
end

return M
