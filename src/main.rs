//! Neovim MCP Server
//!
//! Entry point for the MCP server that exposes Neovim functionality.

use color_eyre::Result;
use nvim_mcp::NvimMcpServer;
use rmcp::ServiceExt;

#[tokio::main]
async fn main() -> Result<()> {
    color_eyre::install()?;

    // Set up logging to stderr (stdout is for MCP protocol)
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("nvim_mcp=debug".parse().unwrap()),
        )
        .with_writer(std::io::stderr)
        .init();

    tracing::info!("Starting nvim-mcp server");
    eprintln!("Starting nvim-mcp server with STDIO transport...");

    // Create and serve the MCP server
    let service = NvimMcpServer::new()
        .serve(rmcp::transport::stdio())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to start MCP server");
            color_eyre::eyre::eyre!("Failed to start MCP server: {}", e)
        })?;

    tracing::info!("MCP server started successfully");

    // Wait for service to complete
    service.waiting().await.map_err(|e| {
        tracing::error!(error = %e, "MCP server error");
        color_eyre::eyre::eyre!("MCP server error: {}", e)
    })?;

    tracing::info!("MCP server shutting down");
    Ok(())
}
