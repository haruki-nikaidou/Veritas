//! The MCP endpoints, served by `app-server`'s `mcp` worker:
//!
//! | Method | Path                                          | Serves                          |
//! |--------|-----------------------------------------------|---------------------------------|
//! | `POST` | `/mcp`                                        | the MCP endpoint                |
//! | `GET`  | `/.well-known/oauth-protected-resource[/…]`   | the protected resource metadata |
//!
//! `/mcp` speaks the Streamable HTTP transport without sessions: every
//! request stands alone, so any replica answers it. It takes a bearer access
//! token of `connection`'s OIDC provider; a request without one, or with one
//! this server does not accept, gets `401` and a `WWW-Authenticate`
//! challenge naming the metadata document (RFC 9728 §5.1), from which an MCP
//! client finds the provider. A request from a page of another origin gets
//! `403`, and the endpoint has no CORS.
//!
//! The metadata is public, so any origin may read it (CORS) and caches may
//! keep it for 5 minutes. It is served at the well-known path and at every
//! path under it, so it is found at the URL the public resource URI implies
//! whether or not a reverse proxy strips a prefix.

pub mod dto;
mod tools;

pub use crate::config::RESOURCE_METADATA_PATH;

use crate::services::access::{AdmitError, AdmitRequest, DescribeResource, McpAccessService};
use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use connection::services::application::ApplicationService;
use connection::services::client_secret::ClientSecretService;
use kanau::processor::Processor;
use membership::services::group::GroupService;
use membership::services::member::MemberService;
use membership::services::resolver::PermissionResolver;
use rmcp::transport::StreamableHttpServerConfig;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::tower::StreamableHttpService;
use tokio_util::sync::CancellationToken;
use tools::VeritasTools;
use tower_http::cors::{Any, CorsLayer};

/// The path of the MCP endpoint.
pub const MCP_PATH: &str = "/mcp";

/// The MCP endpoint and its protected resource metadata.
#[derive(Clone)]
pub struct McpHttp {
    access: McpAccessService,
    tools: VeritasTools,
}

impl McpHttp {
    pub fn new(
        access: McpAccessService,
        members: MemberService,
        groups: GroupService,
        applications: ApplicationService,
        secrets: ClientSecretService,
        resolver: PermissionResolver,
    ) -> Self {
        Self {
            access,
            tools: VeritasTools::new(members, groups, applications, secrets, resolver),
        }
    }

    /// Every endpoint, for the `mcp` worker to serve. `shutdown` ends open
    /// streams.
    pub fn router(self, shutdown: CancellationToken) -> Router {
        let tools = self.tools;
        let service = StreamableHttpService::new(
            move || Ok(tools.clone()),
            LocalSessionManager::default().into(),
            StreamableHttpServerConfig::default()
                // Stateless: any replica serves any request.
                .with_legacy_session_mode(false)
                .with_json_response(true)
                // `Host` is the reverse proxy's; `Origin` is checked on
                // admission.
                .disable_allowed_hosts()
                .with_cancellation_token(shutdown),
        );
        let documents = Router::new()
            .route(RESOURCE_METADATA_PATH, get(metadata))
            .route(
                "/.well-known/oauth-protected-resource/{*path}",
                get(metadata),
            )
            .layer(
                CorsLayer::new()
                    .allow_origin(Any)
                    .allow_methods([Method::GET]),
            );
        let endpoint = Router::new()
            .route_service(MCP_PATH, service)
            .route_layer(middleware::from_fn_with_state(self.access.clone(), admit));
        Router::new()
            .merge(documents)
            .merge(endpoint)
            .with_state(self.access)
    }
}

async fn metadata(State(access): State<McpAccessService>) -> Response {
    match access.process(DescribeResource).await {
        Ok(json) => (
            [
                (header::CONTENT_TYPE, "application/json"),
                (header::CACHE_CONTROL, "public, max-age=300"),
            ],
            json,
        )
            .into_response(),
        Err(error) => internal_error(&error),
    }
}

/// The header `name`; a value that isn't visible ASCII counts as empty,
/// which is never valid.
fn header_text(headers: &HeaderMap, name: HeaderName) -> Option<String> {
    headers
        .get(name)
        .map(|value| value.to_str().unwrap_or_default().to_owned())
}

/// Admit the request and hand the tools its caller, or answer why not.
async fn admit(
    State(access): State<McpAccessService>,
    mut request: Request,
    next: Next,
) -> Response {
    let admitted = access
        .process(AdmitRequest {
            authorization: header_text(request.headers(), header::AUTHORIZATION),
            origin: header_text(request.headers(), header::ORIGIN),
        })
        .await;
    match admitted {
        Ok(caller) => {
            // The tools get the request's headers: not the credential.
            request.headers_mut().remove(header::AUTHORIZATION);
            request.extensions_mut().insert(caller);
            next.run(request).await
        }
        Err(AdmitError::ForbiddenOrigin) => (StatusCode::FORBIDDEN, "Forbidden").into_response(),
        Err(AdmitError::Unauthorized {
            resource_metadata,
            invalid_token,
        }) => challenge(&resource_metadata, invalid_token),
        Err(AdmitError::Internal(error)) => internal_error(&error),
    }
}

/// `401` with the bearer challenge of RFC 6750 §3, naming the protected
/// resource metadata (RFC 9728 §5.1) and the scope to ask for.
fn challenge(resource_metadata: &str, invalid_token: bool) -> Response {
    let error = if invalid_token {
        r#"error="invalid_token", error_description="the access token is invalid or expired", "#
    } else {
        ""
    };
    let value = format!(r#"Bearer {error}resource_metadata="{resource_metadata}", scope="openid""#);
    match HeaderValue::from_str(&value) {
        Ok(value) => (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, value)],
            "Unauthorized",
        )
            .into_response(),
        Err(error) => {
            tracing::error!(%error, "the MCP resource URI does not fit a header");
            (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response()
        }
    }
}

/// `500`, logging `error`.
fn internal_error(error: &base::Error) -> Response {
    tracing::error!(%error, "an MCP endpoint failed");
    (StatusCode::INTERNAL_SERVER_ERROR, "Internal Server Error").into_response()
}
