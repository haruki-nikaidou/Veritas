//! The MCP worker: serves the Model Context Protocol endpoint and its OAuth
//! protected resource metadata on `MCP_LISTEN`.

use super::Services;
use crate::settings::Settings;
use ai_toolset::Toolsets;
use anyhow::Context;
use mcp::rpc::http::McpHttp;
use mcp::services::access::McpAccessService;
use tokio_util::sync::CancellationToken;

/// Bind the listener; the future serves on it until `shutdown` is
/// cancelled, then stops accepting, ends the open streams and finishes the
/// requests in flight. It ends early only when the server fails.
pub async fn serve(
    services: &Services,
    settings: &Settings,
    shutdown: CancellationToken,
) -> anyhow::Result<impl Future<Output = anyhow::Result<()>> + Send + 'static> {
    let addr = settings.mcp_listen;
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("binding the MCP listener to {addr} (MCP_LISTEN)"))?;
    let router = router(services, shutdown.clone());
    tracing::info!(mcp = %addr, "MCP worker listening");
    Ok(async move {
        axum::serve(listener, router)
            .with_graceful_shutdown(shutdown.cancelled_owned())
            .await
            .context("the MCP server failed")
    })
}

/// The MCP endpoints. Paths nobody serves are `404`.
fn router(services: &Services, shutdown: CancellationToken) -> axum::Router {
    McpHttp::new(
        services.provide::<McpAccessService, _>().clone(),
        services.provide::<Toolsets, _>(),
    )
    .router(shutdown)
}
