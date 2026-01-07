-- nvim-mcp: lazy.nvim plugin spec
--
-- Users can import this directly:
--   { import = 'nvim-mcp.lazy' }
--
-- Or use it as reference for their own spec.

return {
  'nvim-mcp',
  dependencies = {
    'MunifTanjim/nui.nvim',
    'MeanderingProgrammer/render-markdown.nvim',
  },
  config = function()
    require('nvim-mcp').setup()
  end,
}
