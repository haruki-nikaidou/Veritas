//! Access tokens as credentials of a resource server in this process: the
//! [`Caller`] of the member a token was issued for, and the application it
//! was issued to. The resource server decides which applications it accepts.

use super::userinfo::bearer;
use super::{TokenService, access_token_hash};
use crate::entities::db::application::ApplicationId;
use crate::entities::db::token::{FindAccessToken, FindTokenGrant};
use crate::services::{application_resource, now_utc};
use auth::services::authenticate::{AuthenticateError, AuthenticateSession};
use base::Error;
use kanau::processor::Processor;
use membership::services::access_rule::{AccessDecision, CheckAccess};
use rebac::Caller;

/// Authenticate the member an access token was issued for, for a resource
/// server in this process. `authorization` is the raw `Authorization` header.
pub struct AuthenticateAccessToken {
    pub authorization: Option<String>,
}

/// Who an access token authenticated, and what it was issued to.
#[derive(Debug, Clone)]
pub struct AccessTokenCaller {
    pub caller: Caller,
    /// The application the token was issued to: its audience.
    pub application: ApplicationId,
    pub scopes: Vec<String>,
}

/// Why an access token did not authenticate.
#[derive(Debug, thiserror::Error)]
pub enum AccessTokenError {
    /// No bearer token at all.
    #[error("no access token")]
    Missing,
    /// Unknown, expired, a service account's, its session ended, or its
    /// member may no longer use the application.
    #[error("invalid_token")]
    Invalid,
    /// Not the client's fault.
    #[error(transparent)]
    Internal(#[from] Error),
}

impl From<sqlx::Error> for AccessTokenError {
    fn from(error: sqlx::Error) -> Self {
        Self::Internal(error.into())
    }
}

impl Processor<AuthenticateAccessToken> for TokenService {
    type Output = AccessTokenCaller;
    type Error = AccessTokenError;

    // No `err`: rejections are expected.
    #[tracing::instrument(name = "Service:AuthenticateAccessToken", skip_all, fields(identity = tracing::field::Empty))]
    async fn process(
        &self,
        input: AuthenticateAccessToken,
    ) -> Result<AccessTokenCaller, AccessTokenError> {
        let header = input
            .authorization
            .as_deref()
            .ok_or(AccessTokenError::Missing)?;
        let token = bearer(header).ok_or(AccessTokenError::Invalid)?;
        let token_hash = access_token_hash(token).ok_or(AccessTokenError::Invalid)?;
        let access = self
            .db
            .process(FindAccessToken { token_hash })
            .await?
            .ok_or(AccessTokenError::Invalid)?;
        if access.expires_at <= now_utc()? {
            return Err(AccessTokenError::Invalid);
        }
        let grant = self
            .db
            .process(FindTokenGrant {
                id: access.grant_id,
            })
            .await?
            .ok_or(AccessTokenError::Invalid)?;
        // A service account's token has neither.
        let (Some(member), Some(session)) = (grant.member_id, grant.session_id) else {
            return Err(AccessTokenError::Invalid);
        };
        let decision = self
            .access
            .process(CheckAccess {
                member,
                resource: application_resource(grant.application_id),
            })
            .await?;
        if let AccessDecision::Deny(_) = decision {
            return Err(AccessTokenError::Invalid);
        }
        let caller = match self
            .authenticator
            .process(AuthenticateSession { session })
            .await
        {
            Ok(caller) => caller,
            Err(AuthenticateError::Rejected(_)) => return Err(AccessTokenError::Invalid),
            Err(AuthenticateError::Internal(error)) => {
                return Err(AccessTokenError::Internal(error));
            }
        };
        telemetry::record_identity(caller.subject());
        Ok(AccessTokenCaller {
            caller,
            application: grant.application_id,
            scopes: access.scopes,
        })
    }
}
