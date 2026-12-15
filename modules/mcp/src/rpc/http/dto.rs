//! The arguments and results of the tools, and their conversions from and
//! to the domain types of the services. They mirror the wire types of the
//! gRPC API field for field; IDs are UUID strings and times RFC 3339 UTC
//! strings.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use connection::entities::db::client_secret::ClientSecretEntity;
use connection::entities::db::oidc_client::{self, OidcClientEntity};
use connection::entities::db::saml_attribute::{self, SamlAttributeEntity};
use connection::entities::db::saml_service_provider::{self, SamlServiceProviderEntity};
use connection::services::application::{ApplicationView, ProtocolView};
use connection::services::oidc_metadata::ProviderEndpoints;
use connection::services::spec::{
    OidcClientSpec, ProtocolSpec, ProxySpec, SamlAttributeSpec, SamlSpec,
};
use membership::services::group::{GroupMembershipView, SubjectGroupsView};
use membership::services::member::MemberView;
use membership::services::page::Page;
use rebac::Subject;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use time::PrimitiveDateTime;
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;

/// An ID string.
pub(super) fn id(text: &str) -> Result<Uuid, String> {
    Uuid::parse_str(text).map_err(|_| "invalid ID".to_owned())
}

/// A stored UTC time, as the results carry it.
fn rfc3339(at: PrimitiveDateTime) -> String {
    at.assume_utc().format(&Rfc3339).unwrap_or_default()
}

/// A stored lifetime as the results carry it; lifetimes are positive.
fn secs(value: i32) -> u32 {
    u32::try_from(value).unwrap_or(0)
}

/// The signed-in member.
#[derive(Debug, Serialize, JsonSchema)]
pub(super) struct Whoami {
    pub member_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// Unset: the site default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
    /// An absolute `https` URL of the member's picture.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_url: Option<String>,
    /// `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub birthday: Option<String>,
}

impl From<MemberView> for Whoami {
    fn from(member: MemberView) -> Self {
        Self {
            member_id: member.id.0.to_string(),
            username: member.username,
            display_name: member.display_name,
            locale: member.locale,
            avatar_url: member.avatar_url,
            birthday: member.birthday.map(|birthday| birthday.to_string()),
        }
    }
}

/// The caller's groups.
#[derive(Debug, Serialize, JsonSchema)]
pub(super) struct MyGroups {
    /// The direct memberships, whatever their validity windows.
    pub groups: Vec<MyGroup>,
    /// Every group the caller counts as a member of now: those of the
    /// memberships open now, and every group above them.
    pub effective_group_ids: Vec<String>,
}

/// A direct membership of the caller.
#[derive(Debug, Serialize, JsonSchema)]
pub(super) struct MyGroup {
    pub group_id: String,
    pub slug: String,
    pub name: String,
    /// When the membership starts to count; unset: it always has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_from: Option<String>,
    /// When the membership stops counting; unset: never.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<String>,
}

impl From<SubjectGroupsView> for MyGroups {
    fn from(view: SubjectGroupsView) -> Self {
        Self {
            groups: view
                .direct
                .into_iter()
                .map(|membership| {
                    let (slug, name) = membership
                        .names
                        .map(|names| (names.group_slug, names.group_name))
                        .unwrap_or_default();
                    MyGroup {
                        group_id: membership.group_id.0.to_string(),
                        slug,
                        name,
                        valid_from: membership.window.from.map(rfc3339),
                        valid_until: membership.window.until.map(rfc3339),
                    }
                })
                .collect(),
            effective_group_ids: view
                .effective
                .into_iter()
                .map(|group| group.0.to_string())
                .collect(),
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(super) struct ListGroupMembersArgs {
    /// The ID of a group the caller is a member of.
    pub group_id: String,
    /// At most 200; unset: 50.
    pub page_size: Option<u32>,
    /// The `next` of the previous page; unset: the first page.
    pub after: Option<String>,
}

/// A page of a group's direct memberships.
#[derive(Debug, Serialize, JsonSchema)]
pub(super) struct GroupMembers {
    pub members: Vec<GroupMember>,
    /// The `after` of the next page; unset on the last page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum SubjectKind {
    Member,
    ServiceAccount,
}

/// A direct membership of a group.
#[derive(Debug, Serialize, JsonSchema)]
pub(super) struct GroupMember {
    pub subject_kind: SubjectKind,
    pub subject_id: String,
    /// Unset while an invited member has not picked one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// When the membership starts to count; unset: it always has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_from: Option<String>,
    /// When the membership stops counting; unset: never.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<String>,
}

impl From<Page<GroupMembershipView>> for GroupMembers {
    fn from(page: Page<GroupMembershipView>) -> Self {
        Self {
            next: page.next.map(|id| id.to_string()),
            members: page
                .items
                .into_iter()
                .map(|membership| {
                    let (subject_kind, subject_id) = match membership.subject {
                        Subject::Member(id) => (SubjectKind::Member, id),
                        Subject::ServiceAccount(id) => (SubjectKind::ServiceAccount, id),
                    };
                    let (username, display_name) = membership
                        .names
                        .map(|names| (names.username, names.display_name))
                        .unwrap_or_default();
                    GroupMember {
                        subject_kind,
                        subject_id: subject_id.to_string(),
                        username,
                        display_name,
                        valid_from: membership.window.from.map(rfc3339),
                        valid_until: membership.window.until.map(rfc3339),
                    }
                })
                .collect(),
        }
    }
}

/// Where relying parties and reverse proxies find this provider.
#[derive(Debug, Serialize, JsonSchema)]
pub(super) struct ProviderInfo {
    pub issuer: String,
    pub discovery_url: String,
    pub jwks_uri: String,
    pub authorization_endpoint: String,
    pub scopes_supported: Vec<String>,
    pub userinfo_endpoint: String,
    pub end_session_endpoint: String,
    pub forward_auth_endpoint: String,
    pub forward_auth_nginx_endpoint: String,
    /// The SAML IdP's entity ID: also its metadata URL.
    pub saml_entity_id: String,
    pub saml_metadata_url: String,
    pub saml_sso_url: String,
    pub saml_slo_url: String,
}

impl From<ProviderEndpoints> for ProviderInfo {
    fn from(endpoints: ProviderEndpoints) -> Self {
        Self {
            issuer: endpoints.issuer,
            discovery_url: endpoints.discovery_url,
            jwks_uri: endpoints.jwks_uri,
            authorization_endpoint: endpoints.authorization_endpoint,
            scopes_supported: endpoints.scopes_supported,
            userinfo_endpoint: endpoints.userinfo_endpoint,
            end_session_endpoint: endpoints.end_session_endpoint,
            forward_auth_endpoint: endpoints.forward_auth_endpoint,
            forward_auth_nginx_endpoint: endpoints.forward_auth_nginx_endpoint,
            saml_entity_id: endpoints.saml_entity_id,
            saml_metadata_url: endpoints.saml_metadata_url,
            saml_sso_url: endpoints.saml_sso_url,
            saml_slo_url: endpoints.saml_slo_url,
        }
    }
}

/// Whether an OIDC client can keep a secret.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum ClientType {
    /// Authenticates with a client secret.
    Confidential,
    /// A native or browser app, which cannot keep a secret.
    Public,
}

impl From<ClientType> for oidc_client::ClientType {
    fn from(value: ClientType) -> Self {
        match value {
            ClientType::Confidential => Self::Confidential,
            ClientType::Public => Self::Public,
        }
    }
}

impl From<oidc_client::ClientType> for ClientType {
    fn from(value: oidc_client::ClientType) -> Self {
        match value {
            oidc_client::ClientType::Confidential => Self::Confidential,
            oidc_client::ClientType::Public => Self::Public,
        }
    }
}

/// Whether members are asked to consent to the scopes a client requests.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum ConsentPolicy {
    /// Members consent to every scope they have not consented to yet.
    #[default]
    Explicit,
    /// An application of the organization itself: consent is skipped.
    FirstParty,
}

impl From<ConsentPolicy> for oidc_client::ConsentPolicy {
    fn from(value: ConsentPolicy) -> Self {
        match value {
            ConsentPolicy::Explicit => Self::Explicit,
            ConsentPolicy::FirstParty => Self::FirstParty,
        }
    }
}

impl From<oidc_client::ConsentPolicy> for ConsentPolicy {
    fn from(value: oidc_client::ConsentPolicy) -> Self {
        match value {
            oidc_client::ConsentPolicy::Explicit => Self::Explicit,
            oidc_client::ConsentPolicy::FirstParty => Self::FirstParty,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum NameIdFormat {
    #[default]
    Persistent,
    EmailAddress,
    Transient,
}

impl From<NameIdFormat> for saml_service_provider::NameIdFormat {
    fn from(value: NameIdFormat) -> Self {
        match value {
            NameIdFormat::Persistent => Self::Persistent,
            NameIdFormat::EmailAddress => Self::EmailAddress,
            NameIdFormat::Transient => Self::Transient,
        }
    }
}

impl From<saml_service_provider::NameIdFormat> for NameIdFormat {
    fn from(value: saml_service_provider::NameIdFormat) -> Self {
        match value {
            saml_service_provider::NameIdFormat::Persistent => Self::Persistent,
            saml_service_provider::NameIdFormat::EmailAddress => Self::EmailAddress,
            saml_service_provider::NameIdFormat::Transient => Self::Transient,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum SloBinding {
    #[default]
    Redirect,
    Post,
}

impl From<SloBinding> for saml_service_provider::SloBinding {
    fn from(value: SloBinding) -> Self {
        match value {
            SloBinding::Redirect => Self::Redirect,
            SloBinding::Post => Self::Post,
        }
    }
}

impl From<saml_service_provider::SloBinding> for SloBinding {
    fn from(value: saml_service_provider::SloBinding) -> Self {
        match value {
            saml_service_provider::SloBinding::Redirect => Self::Redirect,
            saml_service_provider::SloBinding::Post => Self::Post,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(super) enum AttributeNameFormat {
    #[default]
    Unspecified,
    Uri,
    Basic,
}

impl From<AttributeNameFormat> for saml_attribute::AttributeNameFormat {
    fn from(value: AttributeNameFormat) -> Self {
        match value {
            AttributeNameFormat::Unspecified => Self::Unspecified,
            AttributeNameFormat::Uri => Self::Uri,
            AttributeNameFormat::Basic => Self::Basic,
        }
    }
}

impl From<saml_attribute::AttributeNameFormat> for AttributeNameFormat {
    fn from(value: saml_attribute::AttributeNameFormat) -> Self {
        match value {
            saml_attribute::AttributeNameFormat::Unspecified => Self::Unspecified,
            saml_attribute::AttributeNameFormat::Uri => Self::Uri,
            saml_attribute::AttributeNameFormat::Basic => Self::Basic,
        }
    }
}

/// The settings of an OIDC client, as an administrator gives them.
#[derive(Debug, Deserialize, JsonSchema)]
pub(super) struct OidcSettings {
    /// 1–20 URIs, compared byte for byte with a request's `redirect_uri`,
    /// except that `http` on `127.0.0.1` or `[::1]` matches on any port.
    pub redirect_uris: Vec<String>,
    #[serde(default)]
    pub post_logout_redirect_uris: Vec<String>,
    /// Must include `openid`.
    pub allowed_scopes: Vec<String>,
    /// Unset: 3600.
    pub access_token_lifetime_secs: Option<u32>,
    /// Unset: 3600.
    pub id_token_lifetime_secs: Option<u32>,
    /// Unset: 30 days.
    pub refresh_token_lifetime_secs: Option<u32>,
    #[serde(default)]
    pub consent_policy: ConsentPolicy,
    /// The claim the groups are released under; unset: `groups`.
    pub groups_claim: Option<String>,
    /// The claim the roles are released under; unset: `roles`.
    pub roles_claim: Option<String>,
    /// Group IDs; only these groups are released. Empty: every group.
    #[serde(default)]
    pub group_filter: Vec<String>,
    /// Whether the `profile` claims also go in the ID token.
    #[serde(default)]
    pub profile_in_id_token: bool,
    /// Where logout tokens are posted when a session ends.
    pub backchannel_logout_uri: Option<String>,
    /// Unset: true. Only a confidential client may turn it off.
    pub require_pkce: Option<bool>,
    /// Whether the access tokens whose audience is the application are JWTs
    /// (RFC 9068) a resource server verifies itself, with `aud` set to the
    /// client ID; unset: opaque tokens.
    #[serde(default)]
    pub jwt_access_tokens: bool,
}

fn oidc_spec(oidc: OidcSettings) -> Result<OidcClientSpec, String> {
    let group_filter = oidc
        .group_filter
        .iter()
        .map(|group| id(group))
        .collect::<Result<_, _>>()?;
    Ok(OidcClientSpec {
        redirect_uris: oidc.redirect_uris,
        post_logout_redirect_uris: oidc.post_logout_redirect_uris,
        allowed_scopes: oidc.allowed_scopes,
        access_token_lifetime_secs: oidc.access_token_lifetime_secs,
        id_token_lifetime_secs: oidc.id_token_lifetime_secs,
        refresh_token_lifetime_secs: oidc.refresh_token_lifetime_secs,
        consent_policy: oidc.consent_policy.into(),
        groups_claim: oidc.groups_claim,
        roles_claim: oidc.roles_claim,
        group_filter,
        profile_in_id_token: oidc.profile_in_id_token,
        backchannel_logout_uri: oidc.backchannel_logout_uri,
        require_pkce: oidc.require_pkce,
        jwt_access_tokens: oidc.jwt_access_tokens,
    })
}

/// The settings of an application a reverse proxy protects.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub(super) struct ProxySettings {
    /// 1–20 hosts, as browsers send them in `Host`.
    pub hosts: Vec<String>,
}

/// The settings of a SAML 2.0 service provider.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub(super) struct SamlSettings {
    /// The SP's entityID.
    pub entity_id: String,
    /// HTTP-POST assertion consumer service URLs; the first is the default.
    pub acs_urls: Vec<String>,
    #[serde(default)]
    pub name_id_format: NameIdFormat,
    #[serde(default)]
    pub attributes: Vec<SamlAttribute>,
    /// The SP's signing certificate: PEM or bare base64 DER to set it; bare
    /// base64 DER in results.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sp_certificate: Option<String>,
    /// Where logout responses go; unset: the SP can't sign members out here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slo_url: Option<String>,
    /// The binding `slo_url` takes.
    #[serde(default)]
    pub slo_binding: SloBinding,
}

/// An attribute released to a SAML service provider.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub(super) struct SamlAttribute {
    pub name: String,
    #[serde(default)]
    pub name_format: AttributeNameFormat,
    /// The claim it carries, by name.
    pub source: String,
}

fn saml_spec(saml: SamlSettings) -> SamlSpec {
    SamlSpec {
        entity_id: saml.entity_id,
        acs_urls: saml.acs_urls,
        name_id_format: saml.name_id_format.into(),
        attributes: saml
            .attributes
            .into_iter()
            .map(|attribute| SamlAttributeSpec {
                name: attribute.name,
                name_format: attribute.name_format.into(),
                source: attribute.source,
            })
            .collect(),
        sp_certificate: saml.sp_certificate,
        slo_url: saml.slo_url,
        slo_binding: saml.slo_binding.into(),
    }
}

/// The protocol settings a tool was given: exactly one of the three.
pub(super) fn protocol(
    oidc: Option<OidcSettings>,
    proxy: Option<ProxySettings>,
    saml: Option<SamlSettings>,
) -> Result<ProtocolSpec, String> {
    match (oidc, proxy, saml) {
        (Some(oidc), None, None) => Ok(ProtocolSpec::Oidc(oidc_spec(oidc)?)),
        (None, Some(proxy), None) => Ok(ProtocolSpec::Proxy(ProxySpec { hosts: proxy.hosts })),
        (None, None, Some(saml)) => Ok(ProtocolSpec::Saml(saml_spec(saml))),
        _ => Err("give exactly one of oidc, proxy and saml".to_owned()),
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(super) struct ApplicationIdArgs {
    /// The application's ID.
    pub id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(super) struct CreateApplicationArgs {
    /// 1–100 characters.
    pub name: String,
    /// An absolute `https` URL.
    pub icon_url: Option<String>,
    /// An absolute `https` URL.
    pub launch_url: Option<String>,
    /// Needed with `oidc`; ignored otherwise.
    pub client_type: Option<ClientType>,
    /// Give exactly one of `oidc`, `proxy` and `saml`.
    pub oidc: Option<OidcSettings>,
    pub proxy: Option<ProxySettings>,
    pub saml: Option<SamlSettings>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(super) struct UpdateApplicationArgs {
    /// The application's ID.
    pub id: String,
    /// 1–100 characters.
    pub name: String,
    /// An absolute `https` URL; unset removes it.
    pub icon_url: Option<String>,
    /// An absolute `https` URL; unset removes it.
    pub launch_url: Option<String>,
    /// Give exactly one of `oidc`, `proxy` and `saml`: the application's
    /// own protocol.
    pub oidc: Option<OidcSettings>,
    pub proxy: Option<ProxySettings>,
    pub saml: Option<SamlSettings>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub(super) struct RotateClientSecretArgs {
    /// The ID of an application with a confidential OIDC client.
    pub application_id: String,
    /// How long the current secret stays valid, at most 7 days; unset: it
    /// expires at once.
    #[serde(default)]
    pub overlap_secs: u32,
}

/// A client secret, without its value.
#[derive(Debug, Serialize, JsonSchema)]
pub(super) struct ClientSecret {
    pub id: String,
    pub created_at: String,
    /// Unset: it does not expire.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<String>,
}

impl From<ClientSecretEntity> for ClientSecret {
    fn from(secret: ClientSecretEntity) -> Self {
        Self {
            id: secret.id.to_string(),
            created_at: rfc3339(secret.created_at),
            expires_at: secret.expires_at.map(rfc3339),
        }
    }
}

/// An OIDC client, with its settings as stored.
#[derive(Debug, Serialize, JsonSchema)]
pub(super) struct OidcClient {
    /// The application's ID.
    pub client_id: String,
    pub client_type: ClientType,
    pub redirect_uris: Vec<String>,
    pub post_logout_redirect_uris: Vec<String>,
    pub allowed_scopes: Vec<String>,
    pub access_token_lifetime_secs: u32,
    pub id_token_lifetime_secs: u32,
    pub refresh_token_lifetime_secs: u32,
    pub consent_policy: ConsentPolicy,
    /// The client's unexpired secrets, newest first, without their values;
    /// empty in lists.
    pub secrets: Vec<ClientSecret>,
    pub groups_claim: String,
    pub roles_claim: String,
    pub group_filter: Vec<String>,
    pub profile_in_id_token: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backchannel_logout_uri: Option<String>,
    pub require_pkce: bool,
    pub jwt_access_tokens: bool,
}

fn oidc_client(client: OidcClientEntity, secrets: Vec<ClientSecretEntity>) -> OidcClient {
    OidcClient {
        client_id: client.application_id.0.to_string(),
        client_type: client.client_type.into(),
        redirect_uris: client.redirect_uris,
        post_logout_redirect_uris: client.post_logout_redirect_uris,
        allowed_scopes: client.allowed_scopes,
        access_token_lifetime_secs: secs(client.access_token_lifetime_secs),
        id_token_lifetime_secs: secs(client.id_token_lifetime_secs),
        refresh_token_lifetime_secs: secs(client.refresh_token_lifetime_secs),
        consent_policy: client.consent_policy.into(),
        secrets: secrets.into_iter().map(ClientSecret::from).collect(),
        groups_claim: client.groups_claim,
        roles_claim: client.roles_claim,
        group_filter: client
            .group_filter
            .iter()
            .map(ToString::to_string)
            .collect(),
        profile_in_id_token: client.profile_in_id_token,
        backchannel_logout_uri: client.backchannel_logout_uri,
        require_pkce: client.require_pkce,
        jwt_access_tokens: client.jwt_access_tokens,
    }
}

fn saml_settings(
    provider: SamlServiceProviderEntity,
    attributes: Vec<SamlAttributeEntity>,
) -> SamlSettings {
    SamlSettings {
        entity_id: provider.entity_id,
        acs_urls: provider.acs_urls,
        name_id_format: provider.name_id_format.into(),
        attributes: attributes
            .into_iter()
            .map(|attribute| SamlAttribute {
                name: attribute.name,
                name_format: attribute.name_format.into(),
                source: attribute.source.as_str().to_owned(),
            })
            .collect(),
        sp_certificate: provider
            .sp_certificate
            .map(|certificate| STANDARD.encode(certificate)),
        slo_url: provider.slo_url,
        slo_binding: provider.slo_binding.into(),
    }
}

/// An application, with the settings of the one protocol it speaks.
#[derive(Debug, Serialize, JsonSchema)]
pub(super) struct Application {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub launch_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oidc: Option<OidcClient>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxy: Option<ProxySettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saml: Option<SamlSettings>,
    pub created_at: String,
    pub updated_at: String,
}

impl From<ApplicationView> for Application {
    fn from(view: ApplicationView) -> Self {
        let ApplicationView {
            application,
            settings,
        } = view;
        let (oidc, proxy, saml) = match settings {
            ProtocolView::Oidc { client, secrets } => {
                (Some(oidc_client(client, secrets)), None, None)
            }
            ProtocolView::Proxy { hosts } => (None, Some(ProxySettings { hosts }), None),
            ProtocolView::Saml {
                provider,
                attributes,
            } => (None, None, Some(saml_settings(provider, attributes))),
        };
        Self {
            id: application.id.0.to_string(),
            name: application.name,
            icon_url: application.icon_url,
            launch_url: application.launch_url,
            oidc,
            proxy,
            saml,
            created_at: rfc3339(application.created_at),
            updated_at: rfc3339(application.updated_at),
        }
    }
}

/// Every application.
#[derive(Debug, Serialize, JsonSchema)]
pub(super) struct Applications {
    pub applications: Vec<Application>,
}

/// An application just registered.
#[derive(Debug, Serialize, JsonSchema)]
pub(super) struct CreatedApplication {
    pub application: Application,
    /// The first client secret of a confidential OIDC client. Shown only
    /// here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_secret: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub(super) struct Deleted {
    pub deleted: bool,
}

/// A client secret just issued.
#[derive(Debug, Serialize, JsonSchema)]
pub(super) struct RotatedClientSecret {
    pub secret: ClientSecret,
    /// The new secret's value. Shown only here.
    pub client_secret: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proxy() -> Option<ProxySettings> {
        Some(ProxySettings {
            hosts: vec!["app.example.com".to_owned()],
        })
    }

    fn saml() -> Option<SamlSettings> {
        serde_json::from_value(serde_json::json!({
            "entity_id": "https://sp.example.com",
            "acs_urls": ["https://sp.example.com/acs"],
        }))
        .unwrap()
    }

    #[test]
    fn exactly_one_protocol_is_taken() {
        assert!(matches!(
            protocol(None, proxy(), None),
            Ok(ProtocolSpec::Proxy(_))
        ));
        assert!(matches!(
            protocol(None, None, saml()),
            Ok(ProtocolSpec::Saml(_))
        ));
        assert!(protocol(None, None, None).is_err());
        assert!(protocol(None, proxy(), saml()).is_err());
    }
}
