//! The claims of the tokens the token endpoint issues, as pure functions.

use crate::entities::db::token::TokenGrantEntity;
use crate::utils::time::unix_ms;
use serde::Serialize;
use time::PrimitiveDateTime;
use uuid::Uuid;

/// The scopes of a `scope` parameter (RFC 6749 §3.3): sorted and
/// deduplicated.
pub fn parse_scope(text: &str) -> Vec<String> {
    let mut scopes: Vec<String> = text
        .split(' ')
        .filter(|scope| !scope.is_empty())
        .map(str::to_owned)
        .collect();
    scopes.sort_unstable();
    scopes.dedup();
    scopes
}

/// The `amr` values (RFC 8176) of the methods named `methods`
/// ([`method::name`](auth::utils::method::name)), in order of first
/// appearance, then `mfa` when two or more distinct methods were used.
pub fn amr(methods: &[String]) -> Vec<&'static str> {
    let mut values = Vec::new();
    let mut distinct: Vec<&str> = Vec::new();
    for method in methods {
        if !distinct.contains(&method.as_str()) {
            distinct.push(method);
        }
        let value = match method.as_str() {
            "password" => "pwd",
            "totp" | "recovery_code" | "email_code" => "otp",
            "passkey" => "hwk",
            "magic_link" => "email",
            "upstream" => "fed",
            _ => continue,
        };
        if !values.contains(&value) {
            values.push(value);
        }
    }
    if distinct.len() >= 2 {
        values.push("mfa");
    }
    values
}

/// The claims of an ID token (OpenID Connect Core §2).
#[derive(Debug, Clone, Serialize)]
pub struct IdTokenClaims {
    pub iss: String,
    /// The member's ID.
    pub sub: String,
    /// The client's ID.
    pub aud: String,
    pub exp: i64,
    pub iat: i64,
    pub auth_time: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nonce: Option<String>,
    pub amr: Vec<&'static str>,
    /// The member's session the grant is bound to (OpenID Connect
    /// Back-Channel Logout 1.0 §2.1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sid: Option<String>,
    /// The claims about the member the scopes release
    /// ([`MemberClaims`](crate::services::claims::MemberClaims)).
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// The claims of a JWT access token (RFC 9068 §2.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AccessTokenClaims {
    pub iss: String,
    /// The member's ID, or the service account's.
    pub sub: String,
    /// The ID of the application the token is for.
    pub aud: String,
    /// Who the token was issued to: the application, or the service
    /// account.
    pub client_id: String,
    pub exp: i64,
    pub iat: i64,
    pub jti: String,
    /// Space-separated; left out when the token has no scopes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// The member's session the grant is bound to, as in the ID token, so
    /// a resource server can match a logout token to it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sid: Option<String>,
}

impl AccessTokenClaims {
    /// The claims of the access token `jti` of `grant` for `scopes`, valid
    /// from `issued_at` until `expires_at`. `None` if the grant has no
    /// holder.
    pub fn new(
        issuer: &str,
        grant: &TokenGrantEntity,
        scopes: &[String],
        issued_at: PrimitiveDateTime,
        expires_at: PrimitiveDateTime,
        jti: Uuid,
    ) -> Option<Self> {
        let audience = grant.application_id.0;
        // A service account is its own client, so its `sub` is its
        // `client_id` (RFC 9068 §2.2).
        let (sub, client_id) = match (grant.member_id, grant.service_account_id) {
            (Some(member), _) => (member.0, audience),
            (None, Some(account)) => (account.0, account.0),
            (None, None) => return None,
        };
        Some(Self {
            iss: issuer.to_owned(),
            sub: sub.to_string(),
            aud: audience.to_string(),
            client_id: client_id.to_string(),
            exp: unix_secs(expires_at),
            iat: unix_secs(issued_at),
            jti: jti.to_string(),
            scope: (!scopes.is_empty()).then(|| scopes.join(" ")),
            sid: grant.session_id.map(|id| id.to_string()),
        })
    }
}

/// Unix seconds of the UTC time `at`.
pub fn unix_secs(at: PrimitiveDateTime) -> i64 {
    unix_ms(at).div_euclid(1000)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::db::application::ApplicationId;
    use crate::entities::db::token::TokenGrantId;
    use membership::entities::db::member::MemberId;
    use membership::entities::db::service_account::ServiceAccountId;
    use serde_json::json;
    use time::macros::datetime;

    fn names(methods: &[&str]) -> Vec<String> {
        methods.iter().map(|m| (*m).to_owned()).collect()
    }

    #[test]
    fn amr_names_each_kind_of_method_once_and_flags_mfa() {
        assert_eq!(amr(&names(&["passkey"])), ["hwk"]);
        assert_eq!(amr(&names(&["password", "totp"])), ["pwd", "otp", "mfa"]);
        assert_eq!(amr(&names(&["totp", "recovery_code"])), ["otp", "mfa"]);
    }

    #[test]
    fn a_scope_parameter_is_sorted_and_deduplicated() {
        assert_eq!(
            parse_scope("profile openid  profile"),
            ["openid", "profile"]
        );
        assert!(parse_scope("").is_empty());
    }

    #[test]
    fn an_access_token_names_its_audience_and_its_holder() {
        let [application, member, session, account, jti] = [(); 5].map(|()| Uuid::now_v7());
        let issued_at = datetime!(2026-12-01 00:00);
        let expires_at = datetime!(2026-12-01 01:00);
        let of_member = TokenGrantEntity {
            id: TokenGrantId(Uuid::now_v7()),
            application_id: ApplicationId(application),
            member_id: Some(MemberId(member)),
            session_id: Some(session),
            service_account_id: None,
            scopes: Vec::new(),
            auth_time: Some(issued_at),
            auth_methods: Some(Vec::new()),
            created_at: issued_at,
            expires_at,
        };
        let claims = |grant: &TokenGrantEntity, scopes: &[&str]| {
            let scopes = names(scopes);
            let claims = AccessTokenClaims::new(
                "https://id.example",
                grant,
                &scopes,
                issued_at,
                expires_at,
                jti,
            );
            serde_json::to_value(claims.unwrap()).unwrap()
        };
        assert_eq!(
            claims(&of_member, &["openid", "profile"]),
            json!({
                "iss": "https://id.example",
                "sub": member.to_string(),
                "aud": application.to_string(),
                "client_id": application.to_string(),
                "exp": 1_796_086_800,
                "iat": 1_796_083_200,
                "jti": jti.to_string(),
                "scope": "openid profile",
                "sid": session.to_string(),
            })
        );

        let of_account = TokenGrantEntity {
            member_id: None,
            session_id: None,
            service_account_id: Some(ServiceAccountId(account)),
            auth_time: None,
            auth_methods: None,
            ..of_member
        };
        assert_eq!(
            claims(&of_account, &[]),
            json!({
                "iss": "https://id.example",
                "sub": account.to_string(),
                "aud": application.to_string(),
                "client_id": account.to_string(),
                "exp": 1_796_086_800,
                "iat": 1_796_083_200,
                "jti": jti.to_string(),
            })
        );
    }
}
