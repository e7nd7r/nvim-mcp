//! MCP server handler

use color_eyre::eyre::Result;
use nvim_mcp::NvimMcpServer;
use rmcp::ServiceExt;

use super::App;

impl App {
    /// Run the MCP server
    pub async fn run_mcp(&self) -> Result<()> {
        // Set up logging to stderr (stdout is for MCP protocol)
        tracing_subscriber::fmt()
            .with_env_filter(
                tracing_subscriber::EnvFilter::from_default_env()
                    .add_directive("nvim_mcp=debug".parse().unwrap()),
            )
            .with_writer(std::io::stderr)
            .init();

        tracing::info!("Starting nvim-mcp server");

        let service = NvimMcpServer::new()
            .serve(rmcp::transport::stdio())
            .await
            .map_err(|e| {
                tracing::error!(error = %e, "Failed to start MCP server");
                color_eyre::eyre::eyre!("Failed to start MCP server: {}", e)
            })?;

        service.waiting().await.map_err(|e| {
            tracing::error!(error = %e, "MCP server error");
            color_eyre::eyre::eyre!("MCP server error: {}", e)
        })?;

        Ok(())
    }
}
