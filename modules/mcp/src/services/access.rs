//! `McpAccessService`: who may call the MCP endpoint.
//!
//! The endpoint is an OAuth 2.0 protected resource. A request is admitted
//! with an access token of `connection`'s OIDC provider, issued to an
//! application `@mcp/server` lists ([`McpServerConfig::clients`]), for a
//! member whose session is live. The provider does not bind tokens to a
//! resource (RFC 8707), so the list of applications is what keeps a token
//! issued to any other application out.
//!
//! A request whose `Origin` is not the resource's own is refused before its
//! token is looked at: the endpoint is not for pages of other sites.

use crate::config::{McpServerConfig, ResourceUri};
use base::services::config::{ConfigLoader, LoadConfig};
use connection::services::oidc_metadata::{GetIssuer, OidcMetadataService};
use connection::services::token::{
    AccessTokenCaller, AccessTokenError, AuthenticateAccessToken, TokenService,
};
use kanau::processor::Processor;
use rebac::Caller;
use serde_json::json;

/// Admits requests to the MCP endpoint and describes it.
#[derive(Clone)]
pub struct McpAccessService {
    config: ConfigLoader,
    tokens: TokenService,
    metadata: OidcMetadataService,
}

impl McpAccessService {
    pub const fn new(
        config: ConfigLoader,
        tokens: TokenService,
        metadata: OidcMetadataService,
    ) -> Self {
        Self {
            config,
            tokens,
            metadata,
        }
    }
}

/// Admit one request to the MCP endpoint: its `Authorization` and `Origin`
/// headers.
pub struct AdmitRequest {
    pub authorization: Option<String>,
    pub origin: Option<String>,
}

/// Why a request was not admitted.
#[derive(Debug, thiserror::Error)]
pub enum AdmitError {
    /// `Origin` names another site.
    #[error("forbidden origin")]
    ForbiddenOrigin,
    /// No token (`invalid_token: false`) or one this server does not accept.
    #[error("unauthorized")]
    Unauthorized {
        /// Where the protected resource metadata is, for the challenge.
        resource_metadata: String,
        invalid_token: bool,
    },
    /// Not the client's fault.
    #[error(transparent)]
    Internal(#[from] base::Error),
}

/// The RFC 9728 protected resource metadata, as JSON text.
pub struct DescribeResource;

/// Whether `origin` names a site other than the resource's own. A request
/// without `Origin` does not come from a page.
fn is_foreign(config: &McpServerConfig, origin: Option<&str>) -> bool {
    origin.is_some_and(|origin| origin != config.resource.origin())
}

/// Decide a request with `Origin` header `origin` whose access token
/// authenticated as `token`: the caller, when the origin is not foreign and
/// the token was issued to an application `config` lists.
pub fn admit(
    config: &McpServerConfig,
    origin: Option<&str>,
    token: Result<AccessTokenCaller, AccessTokenError>,
) -> Result<Caller, AdmitError> {
    if is_foreign(config, origin) {
        return Err(AdmitError::ForbiddenOrigin);
    }
    let unauthorized = |invalid_token| AdmitError::Unauthorized {
        resource_metadata: config.resource.metadata_url().to_owned(),
        invalid_token,
    };
    match token {
        Ok(token) if config.clients.contains(&token.application.0) => Ok(token.caller),
        Ok(token) => {
            tracing::debug!(
                application = %token.application.0,
                "rejected an access token of an application @mcp/server does not list"
            );
            Err(unauthorized(true))
        }
        Err(AccessTokenError::Missing) => Err(unauthorized(false)),
        Err(AccessTokenError::Invalid) => Err(unauthorized(true)),
        Err(AccessTokenError::Internal(error)) => Err(AdmitError::Internal(error)),
    }
}

/// The protected resource metadata (RFC 9728 §2) of `resource`, whose
/// authorization server is `issuer`.
pub fn resource_metadata(resource: &ResourceUri, issuer: &str) -> serde_json::Value {
    json!({
        "resource": resource.as_str(),
        "authorization_servers": [issuer],
        "scopes_supported": ["openid"],
        "bearer_methods_supported": ["header"],
    })
}

impl Processor<AdmitRequest> for McpAccessService {
    type Output = Caller;
    type Error = AdmitError;

    // No `err`: rejections are expected.
    #[tracing::instrument(name = "Service:AdmitRequest", skip_all, fields(identity = tracing::field::Empty))]
    async fn process(&self, input: AdmitRequest) -> Result<Caller, AdmitError> {
        let config = self
            .config
            .process(LoadConfig::<McpServerConfig>::new())
            .await?;
        let origin = input.origin.as_deref();
        if is_foreign(&config, origin) {
            return Err(AdmitError::ForbiddenOrigin);
        }
        let token = self
            .tokens
            .process(AuthenticateAccessToken {
                authorization: input.authorization,
            })
            .await;
        let caller = admit(&config, origin, token)?;
        telemetry::record_identity(caller.subject());
        Ok(caller)
    }
}

impl Processor<DescribeResource> for McpAccessService {
    type Output = String;
    type Error = base::Error;

    #[tracing::instrument(name = "Service:DescribeResource", skip_all, err)]
    async fn process(&self, _: DescribeResource) -> Result<String, base::Error> {
        let config = self
            .config
            .process(LoadConfig::<McpServerConfig>::new())
            .await?;
        let issuer = self.metadata.process(GetIssuer).await?;
        Ok(resource_metadata(&config.resource, &issuer).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use connection::entities::db::application::ApplicationId;
    use rebac::{AuthMethod, Subject};
    use std::time::SystemTime;
    use uuid::Uuid;

    const LISTED: Uuid = Uuid::from_u128(1);
    const UNLISTED: Uuid = Uuid::from_u128(2);
    const MEMBER: Uuid = Uuid::from_u128(3);

    fn config() -> McpServerConfig {
        McpServerConfig {
            clients: vec![LISTED],
            ..McpServerConfig::default()
        }
    }

    #[allow(clippy::disallowed_methods)]
    fn token(application: Uuid) -> Result<AccessTokenCaller, AccessTokenError> {
        Ok(AccessTokenCaller {
            caller: Caller::new(
                Subject::Member(MEMBER),
                Uuid::from_u128(4),
                SystemTime::UNIX_EPOCH,
                vec![AuthMethod::Passkey],
            ),
            application: ApplicationId(application),
            scopes: vec!["openid".to_owned()],
        })
    }

    #[test]
    fn a_token_of_a_listed_application_is_admitted() {
        let caller = admit(&config(), None, token(LISTED));
        assert!(matches!(caller, Ok(caller) if caller.subject() == Subject::Member(MEMBER)));
    }

    #[test]
    fn a_token_of_another_application_is_invalid() {
        assert!(matches!(
            admit(&config(), None, token(UNLISTED)),
            Err(AdmitError::Unauthorized {
                invalid_token: true,
                ..
            })
        ));
    }

    #[test]
    fn a_missing_token_is_challenged_without_an_error() {
        let admitted = admit(&config(), None, Err(AccessTokenError::Missing));
        assert!(matches!(
            admitted,
            Err(AdmitError::Unauthorized { resource_metadata, invalid_token: false })
                if resource_metadata
                    == "http://localhost:8001/.well-known/oauth-protected-resource/mcp"
        ));
    }

    #[test]
    fn a_token_the_provider_rejects_is_invalid() {
        assert!(matches!(
            admit(&config(), None, Err(AccessTokenError::Invalid)),
            Err(AdmitError::Unauthorized {
                invalid_token: true,
                ..
            })
        ));
    }

    #[test]
    fn only_the_resources_own_origin_is_admitted() {
        assert!(matches!(
            admit(&config(), Some("https://evil.example"), token(LISTED)),
            Err(AdmitError::ForbiddenOrigin)
        ));
        assert!(admit(&config(), Some("http://localhost:8001"), token(LISTED)).is_ok());
    }
}
