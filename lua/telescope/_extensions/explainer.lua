-- Telescope extension for nvim-mcp explainer
--
-- Usage:
--   :Telescope explainer
--   require('telescope').extensions.explainer.explainer()

local has_telescope, telescope = pcall(require, 'telescope')
if not has_telescope then
  return
end

local pickers = require('telescope.pickers')
local finders = require('telescope.finders')
local conf = require('telescope.config').values
local actions = require('telescope.actions')
local action_state = require('telescope.actions.state')
local entry_display = require('telescope.pickers.entry_display')

local function get_explanations()
  local nvim_mcp = require('nvim-mcp')
  return nvim_mcp.explainer.list()
end

local function explainer_picker(opts)
  opts = opts or {}

  local explanations = get_explanations()

  if #explanations == 0 then
    vim.notify('No explanations found', vim.log.levels.INFO)
    return
  end

  local displayer = entry_display.create({
    separator = ' ',
    items = {
      { width = 3 },  -- icon
      { width = 30 }, -- title
      { width = 10 }, -- steps
      { remaining = true }, -- description
    },
  })

  local make_display = function(entry)
    return displayer({
      { '', 'TelescopeResultsIdentifier' },
      { entry.value.title or entry.value.id, 'TelescopeResultsNormal' },
      { string.format('(%d steps)', entry.value.step_count), 'TelescopeResultsComment' },
      { entry.value.description or '', 'TelescopeResultsComment' },
    })
  end

  pickers.new(opts, {
    prompt_title = 'Explanations',
    finder = finders.new_table({
      results = explanations,
      entry_maker = function(exp)
        return {
          value = exp,
          display = make_display,
          ordinal = (exp.title or '') .. ' ' .. exp.id .. ' ' .. (exp.description or ''),
        }
      end,
    }),
    sorter = conf.generic_sorter(opts),
    attach_mappings = function(prompt_bufnr, map)
      actions.select_default:replace(function()
        actions.close(prompt_bufnr)
        local selection = action_state.get_selected_entry()
        if selection then
          local nvim_mcp = require('nvim-mcp')
          nvim_mcp.explainer.play(selection.value.id)
        end
      end)
      return true
    end,
  }):find()
end

return telescope.register_extension({
  exports = {
    explainer = explainer_picker,
  },
})
