# nvim-mcp

MCP server + Neovim plugin for Claude Code integration.

## Components

1. **MCP Server** (Rust) - Exposes nvim commands as MCP tools
2. **Neovim Plugin** (Lua) - Auto-starts socket listener per project

## Installation

### MCP Server

```bash
cargo build --release
# Binary at: target/release/nvim_mcp
```

Add to your `.mcp.json`:

```json
{
  "mcpServers": {
    "nvim": {
      "command": "/path/to/nvim_mcp",
      "args": [],
      "env": {}
    }
  }
}
```

### Neovim Plugin (lazy.nvim)

```lua
{
  dir = "~/repos/nvim-mcp",  -- Local path to this repo
  name = "nvim-mcp",
  config = function()
    require("nvim-mcp").setup({
      -- auto_start = true,        -- Start socket if .nvim/ exists (default)
      -- auto_create_dir = false,  -- Create .nvim/ if missing (default: false)
      -- notify = true,            -- Show notifications (default)
    })
  end,
}
```

## Usage

The plugin automatically starts a socket at `.nvim/nvim.sock` when you open nvim in a directory containing a `.nvim/` folder.

### Commands

- `:McpStart` - Manually start the socket listener
- `:McpStop` - Stop the socket listener
- `:McpStatus` - Show current status

### Per-Project Setup

Create a `.nvim/` directory in your project:

```bash
mkdir .nvim
```

The socket will auto-start next time you open nvim in that project.

## How It Works

```
┌─────────────────┐         ┌─────────────────┐
│   Claude Code   │         │     Neovim      │
│                 │         │                 │
│  ┌───────────┐  │  Unix   │  ┌───────────┐  │
│  │ nvim_mcp  │──┼─Socket──┼──│ nvim-mcp  │  │
│  │  (Rust)   │  │         │  │  (Lua)    │  │
│  └───────────┘  │         │  └───────────┘  │
└─────────────────┘         └─────────────────┘
        │                           │
        └───── .nvim/nvim.sock ─────┘
```

## Security

- Socket uses restrictive permissions (`chmod 600`)
- Only accessible by your user
- Auto-cleaned on nvim exit
- Per-project isolation
