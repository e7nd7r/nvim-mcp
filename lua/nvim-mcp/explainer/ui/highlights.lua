-- nvim-mcp/explainer/ui/highlights.lua
-- Extmarks for code region highlighting

local M = {}

local ns = vim.api.nvim_create_namespace('nvim-mcp-explainer')

-- Highlight groups mapping
local hl_groups = {
  primary = 'NvimMcpExplainerPrimary',
  secondary = 'NvimMcpExplainerSecondary',
  context = 'NvimMcpExplainerContext',
}

--- Setup highlight groups
local function setup_highlights()
  -- Only setup once
  if vim.g.nvim_mcp_explainer_hl_setup then
    return
  end
  vim.g.nvim_mcp_explainer_hl_setup = true

  -- Primary: bright yellow-ish background (main focus)
  vim.api.nvim_set_hl(0, 'NvimMcpExplainerPrimary', {
    bg = '#3a3a00',
    default = true,
  })

  -- Secondary: subtle gray background (supporting code)
  vim.api.nvim_set_hl(0, 'NvimMcpExplainerSecondary', {
    bg = '#2a2a2a',
    default = true,
  })

  -- Context: very subtle background (context/reference)
  vim.api.nvim_set_hl(0, 'NvimMcpExplainerContext', {
    bg = '#1a1a1a',
    default = true,
  })

  -- Sign column icons
  vim.api.nvim_set_hl(0, 'NvimMcpExplainerSign', {
    fg = '#ffcc00',
    bold = true,
    default = true,
  })
end

--- Apply highlight to a buffer region
---@param bufnr integer
---@param marker Marker
function M.apply(bufnr, marker)
  setup_highlights()

  local hl_group = hl_groups[marker.highlight_type] or hl_groups.primary
  local line_count = vim.api.nvim_buf_line_count(bufnr)

  -- Clamp line numbers to valid range
  local start_line = math.max(1, math.min(marker.start_line, line_count))
  local end_line = math.max(1, math.min(marker.end_line, line_count))

  for line = start_line, end_line do
    pcall(vim.api.nvim_buf_add_highlight, bufnr, ns, hl_group, line - 1, 0, -1)
  end

  -- Add sign for primary markers
  if marker.highlight_type == 'primary' or marker.highlight_type == nil then
    -- Define sign if not exists
    pcall(vim.fn.sign_define, 'NvimMcpExplainerMark', {
      text = '',
      texthl = 'NvimMcpExplainerSign',
    })

    pcall(vim.fn.sign_place, 0, 'nvim-mcp-explainer', 'NvimMcpExplainerMark', bufnr, {
      lnum = start_line,
      priority = 100,
    })
  end
end

--- Clear highlights from a buffer
---@param bufnr integer
function M.clear(bufnr)
  pcall(vim.api.nvim_buf_clear_namespace, bufnr, ns, 0, -1)
  pcall(vim.fn.sign_unplace, 'nvim-mcp-explainer', { buffer = bufnr })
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
