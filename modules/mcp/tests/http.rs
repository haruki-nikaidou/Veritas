//! The MCP endpoint end to end: the challenge without a token, the protected
//! resource metadata, the origin check, the list of applications whose
//! tokens are accepted, the tools a member is listed, and tools running as
//! the token's member.
//!
//! Needs PostgreSQL (`DATABASE_URL`; the test gets a fresh database), Redis
//! (`REDIS_URL`, default `redis://127.0.0.1:6379`) and Iggy (`IGGY_URL`,
//! default `iggy://iggy:iggy@127.0.0.1:8090`, with the stream `IGGY_STREAM`,
//! default `airi`, and the topics provisioned).
//!
//! One test function only: configuration is cached in the Redis every test
//! database shares, so only one test may write `@mcp/server`.

use ai_toolset::{Toolsets, toolset};
use auth::services::authenticate::Authenticator;
use auth::services::secret::ServiceAccountSecretService;
use auth::services::session::{CreateSession, SessionService};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, Response, StatusCode, header};
use base::entities::redis::RedisDb;
use base::services::config::{ConfigLoader, ConfigUpdater, UpdateConfig};
use connection::entities::db::application::ApplicationId;
use connection::entities::redis::authorization::CodeState;
use connection::services::application::ApplicationService;
use connection::services::application_resource;
use connection::services::authorization_code::{AuthorizationCodeService, IssueCode};
use connection::services::claims::{ClaimsService, NoExtraClaims};
use connection::services::client_secret::ClientSecretService;
use connection::services::oidc_metadata::OidcMetadataService;
use connection::services::signing_key::SigningKeyService;
use connection::services::token::{ExchangeToken, TokenService};
use kanau::processor::Processor;
use mcp::config::McpServerConfig;
use mcp::rpc::http::McpHttp;
use mcp::services::access::McpAccessService;
use membership::entities::db::member::MemberId;
use membership::services::access_rule::{CreateAccessRule, ResourceAccessService};
use membership::services::authz_cache::membership_db;
use membership::services::group::GroupService;
use membership::services::member::MemberService;
use membership::services::permission_sync::{PermissionSyncService, SyncPermissions};
use membership::services::query::MembershipQueryService;
use membership::services::resolver::PermissionResolver;
use rebac::{AuthMethod, Subject};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
use tower::ServiceExt;
use uuid::Uuid;
use wakuwaku::deps::iggy::prelude::{Client, IggyClient};
use wakuwaku::entity::redis::RedisSource;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly, ReadWrite};
use wakuwaku::iggy::Publisher;

/// The PKCE example of RFC 7636 Appendix B.
const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
const REDIRECT_URI: &str = "http://localhost:33418/callback";
/// Where the default `@mcp/server` publishes its metadata.
const METADATA_URL: &str = "http://localhost:8001/.well-known/oauth-protected-resource/mcp";

struct Env {
    pool: PgPool,
    sessions: SessionService,
    access: ResourceAccessService,
    codes: AuthorizationCodeService,
    tokens: TokenService,
    config: ConfigUpdater,
    router: Router,
}

async fn env(pool: PgPool) -> Env {
    let connection = redis::Client::open(
        std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://127.0.0.1:6379".into()),
    )
    .unwrap()
    .get_connection_manager()
    .await
    .unwrap();
    let redis: RedisDb<ReadWrite> = Db::new(RedisSource::new(connection));
    let iggy = IggyClient::from_connection_string(
        &std::env::var("IGGY_URL").unwrap_or_else(|_| "iggy://iggy:iggy@127.0.0.1:8090".into()),
    )
    .unwrap();
    iggy.connect().await.unwrap();
    let publisher = Publisher::new(
        Arc::new(iggy),
        &std::env::var("IGGY_STREAM").unwrap_or_else(|_| "airi".into()),
    )
    .unwrap();
    let resolver = PermissionResolver::new(
        Db::<PgSource, ReadOnly>::new(PgSource::new(pool.clone())),
        redis.clone(),
    );
    let db = membership_db(Db::new(PgSource::new(pool.clone())), redis.clone());
    PermissionSyncService::new(db.clone())
        .process(SyncPermissions {
            specs: membership::permissions::PERMISSIONS
                .iter()
                .chain(connection::permissions::PERMISSIONS)
                .copied()
                .collect(),
        })
        .await
        .unwrap();
    let pg = || Db::<PgSource, ReadWrite>::new(PgSource::new(pool.clone()));
    let config = ConfigLoader::new(Db::new(PgSource::new(pool.clone())), redis.clone());
    let sessions = SessionService::new(pg(), redis.clone(), publisher.clone(), config.clone());
    let authenticator = Authenticator::new(
        sessions.clone(),
        ServiceAccountSecretService::new(pg(), redis.clone(), publisher.clone()),
        resolver.clone(),
        config.clone(),
    );
    let access = ResourceAccessService::new(db.clone(), resolver.clone());
    let codes = AuthorizationCodeService::new(redis.clone());
    let keys = SigningKeyService::new(pg(), redis.clone(), config.clone());
    let claims = ClaimsService::new(
        MembershipQueryService::new(Db::<PgSource, ReadOnly>::new(PgSource::new(pool.clone()))),
        Arc::new(NoExtraClaims),
    );
    let secrets = ClientSecretService::new(pg(), publisher.clone());
    let tokens = TokenService::new(
        pg(),
        config.clone(),
        secrets.clone(),
        codes.clone(),
        keys.clone(),
        authenticator,
        sessions.clone(),
        access.clone(),
        claims,
    );
    let toolsets = Toolsets::new(vec![
        toolset(membership::ai::Directory::new(
            MemberService::new(db.clone(), publisher.clone(), config.clone()),
            GroupService::new(db, publisher.clone(), resolver.clone()),
            resolver.clone(),
        )),
        toolset(connection::ai::Applications::new(
            ApplicationService::new(pg(), publisher, config.clone(), access.clone()),
            secrets,
            resolver,
        )),
    ]);
    let router = McpHttp::new(
        McpAccessService::new(
            config.clone(),
            tokens.clone(),
            OidcMetadataService::new(config, redis.clone(), keys),
        ),
        &toolsets,
    )
    .router(CancellationToken::new());
    Env {
        config: ConfigUpdater::new(pg(), redis),
        sessions,
        access,
        codes,
        tokens,
        router,
        pool,
    }
}

/// An active member named `username`.
async fn member(pool: &PgPool, username: &str) -> MemberId {
    let id = Uuid::now_v7();
    sqlx::query(r#"INSERT INTO "membership"."subject" ("id", "kind") VALUES ($1, 'member')"#)
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        r#"INSERT INTO "membership"."member" ("id", "state", "username", "display_name")
           VALUES ($1, 'active', $2, 'Alice')"#,
    )
    .bind(id)
    .bind(username)
    .execute(pool)
    .await
    .unwrap();
    MemberId(id)
}

/// Make `member` root.
async fn make_root(pool: &PgPool, member: MemberId) {
    sqlx::query(
        r#"INSERT INTO "membership"."organization_role_grant"
               ("id", "role_id", "role_kind", "subject_id", "subject_kind")
           SELECT $1, "id", "kind", $3, 'member' FROM "membership"."role" WHERE "id" = $2::uuid"#,
    )
    .bind(Uuid::now_v7())
    .bind("00000000-0000-7000-8000-000000000001")
    .bind(member.0)
    .execute(pool)
    .await
    .unwrap();
}

/// A public OIDC client, as an administrator registers one for an MCP
/// client, whose access rule admits only its owner `owner`.
async fn application(env: &Env, owner: MemberId) -> ApplicationId {
    let id = ApplicationId(Uuid::now_v7());
    sqlx::query(
        r#"INSERT INTO "connection"."application" ("id", "name", "protocol")
           VALUES ($1, 'MCP client', 'oidc')"#,
    )
    .bind(id.0)
    .execute(&env.pool)
    .await
    .unwrap();
    sqlx::query(
        r#"INSERT INTO "connection"."oidc_client"
               ("application_id", "client_type", "redirect_uris", "allowed_scopes",
                "access_token_lifetime_secs", "id_token_lifetime_secs",
                "refresh_token_lifetime_secs", "consent_policy")
           VALUES ($1, 'public', ARRAY[$2], ARRAY['openid', 'offline_access'],
                   3600, 3600, 2592000, 'explicit')"#,
    )
    .bind(id.0)
    .bind(REDIRECT_URI)
    .execute(&env.pool)
    .await
    .unwrap();
    env.access
        .process(CreateAccessRule {
            resource: application_resource(id),
            owner: Some(Subject::Member(owner.0)),
        })
        .await
        .unwrap();
    id
}

/// An access token of `application` for a fresh session of `member`.
async fn access_token(env: &Env, application: ApplicationId, member: MemberId) -> String {
    let session = env
        .sessions
        .process(CreateSession {
            member,
            methods: vec![AuthMethod::Passkey],
            ip: None,
            user_agent: None,
        })
        .await
        .unwrap()
        .session
        .id;
    let code = env
        .codes
        .process(IssueCode {
            grant: CodeState {
                grant_id: Uuid::now_v7(),
                application_id: application.0,
                redirect_uri: REDIRECT_URI.to_owned(),
                code_challenge: Some(CHALLENGE.to_owned()),
                scopes: vec!["openid".to_owned()],
                nonce: None,
                member_id: member.0,
                session_id: session,
                auth_time_unix_ms: 1_764_000_000_000,
                auth_methods: vec!["passkey".to_owned()],
            },
        })
        .await
        .unwrap();
    let params = [
        ("grant_type", "authorization_code"),
        ("client_id", &application.0.to_string()),
        ("code", &code),
        ("redirect_uri", REDIRECT_URI),
        ("code_verifier", VERIFIER),
    ]
    .map(|(name, value)| (name.to_owned(), value.to_owned()))
    .to_vec();
    env.tokens
        .process(ExchangeToken {
            params,
            authorization: None,
        })
        .await
        .unwrap()
        .access_token
}

/// A JSON-RPC `POST /mcp` with the bearer `token`, if any, as an MCP client
/// sends it.
fn rpc(token: Option<&str>) -> axum::http::request::Builder {
    let request = Request::post("/mcp")
        .header(header::HOST, "localhost:8001")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream");
    match token {
        Some(token) => request.header(header::AUTHORIZATION, format!("Bearer {token}")),
        None => request,
    }
}

async fn send(env: &Env, request: Request<Body>) -> Response<Body> {
    env.router.clone().oneshot(request).await.unwrap()
}

async fn post(env: &Env, token: Option<&str>, body: &Value) -> Response<Body> {
    let request = rpc(token).body(Body::from(body.to_string())).unwrap();
    send(env, request).await
}

async fn text(response: Response<Body>) -> String {
    String::from_utf8(
        to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap()
}

fn challenge(response: &Response<Body>) -> &str {
    response.headers()[header::WWW_AUTHENTICATE]
        .to_str()
        .unwrap()
}

/// The `result` of calling the tool `name` with `arguments` as the member
/// of `token`.
async fn call(env: &Env, token: &str, name: &str, arguments: Value) -> Value {
    let body = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {"name": name, "arguments": arguments},
    });
    let response = post(env, Some(token), &body).await;
    assert_eq!(response.status(), StatusCode::OK);
    let mut answer: Value = serde_json::from_str(&text(response).await).unwrap();
    answer["result"].take()
}

/// A top-level group whose direct members are `members`.
async fn group(pool: &PgPool, slug: &str, members: &[MemberId]) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(r#"INSERT INTO "membership"."group" ("id", "slug", "name") VALUES ($1, $2, $2)"#)
        .bind(id)
        .bind(slug)
        .execute(pool)
        .await
        .unwrap();
    for member in members {
        sqlx::query(
            r#"INSERT INTO "membership"."group_membership" ("group_id", "subject_id")
               VALUES ($1, $2)"#,
        )
        .bind(id)
        .bind(member.0)
        .execute(pool)
        .await
        .unwrap();
    }
    id
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_endpoint_admits_tokens_of_listed_applications_only(pool: PgPool) {
    let env = env(pool).await;
    let alice = member(&env.pool, "alice").await;
    let bob = member(&env.pool, "bob").await;
    let admin = member(&env.pool, "admin").await;
    // Before anything asks the resolver about them: it caches what it loads.
    make_root(&env.pool, admin).await;
    let family = group(&env.pool, "family", &[alice, bob]).await;
    let others = group(&env.pool, "others", &[bob]).await;
    let listed = application(&env, alice).await;
    let unlisted = application(&env, alice).await;
    let admins = application(&env, admin).await;
    let listed_token = access_token(&env, listed, alice).await;
    let unlisted_token = access_token(&env, unlisted, alice).await;
    let admin_token = access_token(&env, admins, admin).await;
    env.config
        .process(UpdateConfig {
            value: McpServerConfig {
                clients: vec![listed.0, admins.0],
                ..McpServerConfig::default()
            },
            by: None,
        })
        .await
        .unwrap();
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});

    // Without a token: a bare challenge that names the metadata.
    let response = post(&env, None, &list).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        challenge(&response),
        format!(r#"Bearer resource_metadata="{METADATA_URL}", scope="openid""#)
    );

    // The metadata names the resource and the provider.
    let request = Request::get("/.well-known/oauth-protected-resource/mcp")
        .body(Body::empty())
        .unwrap();
    let response = send(&env, request).await;
    assert_eq!(response.status(), StatusCode::OK);
    let metadata: Value = serde_json::from_str(&text(response).await).unwrap();
    assert_eq!(metadata["resource"], "http://localhost:8001/mcp");
    assert_eq!(
        metadata["authorization_servers"],
        json!(["http://localhost:8000"])
    );

    // A page of another site, even with a good token.
    let request = rpc(Some(&listed_token))
        .header(header::ORIGIN, "https://evil.example")
        .body(Body::from(list.to_string()))
        .unwrap();
    assert_eq!(send(&env, request).await.status(), StatusCode::FORBIDDEN);

    // A token of an application `@mcp/server` does not list.
    let response = post(&env, Some(&unlisted_token), &list).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert!(challenge(&response).contains(r#"error="invalid_token""#));
    assert!(challenge(&response).contains(METADATA_URL));

    // A token of a listed one reaches the tools its member may use: alice
    // holds no permission on the registry, so none of its tools.
    let response = post(&env, Some(&listed_token), &list).await;
    assert_eq!(response.status(), StatusCode::OK);
    let tools = text(response).await;
    assert!(tools.contains(r#""directory_group_members""#), "{tools}");
    assert!(!tools.contains(r#""applications_"#), "{tools}");

    // Root is listed the registry's tools, and no tool about the members of
    // its groups: it is in none.
    let tools = text(post(&env, Some(&admin_token), &list).await).await;
    assert!(tools.contains(r#""applications_list""#), "{tools}");
    assert!(tools.contains(r#""applications_rotate_secret""#), "{tools}");
    assert!(!tools.contains(r#""directory_group_members""#), "{tools}");
    let registry = call(&env, &admin_token, "applications_list", json!({})).await;
    let applications = registry["structuredContent"]["applications"].as_array();
    assert_eq!(applications.map(Vec::len), Some(3), "{registry}");

    // And they run as its member.
    let whoami = call(&env, &listed_token, "directory_me", json!({})).await;
    assert_eq!(
        whoami["structuredContent"],
        json!({
            "member_id": alice.0.to_string(),
            "username": "alice",
            "display_name": "Alice",
        }),
        "{whoami}"
    );

    // A member sees the members of its own groups, and of no other.
    let arguments = json!({"group_id": family.to_string()});
    let members = call(&env, &listed_token, "directory_group_members", arguments).await;
    let mut usernames: Vec<&str> = members["structuredContent"]["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|member| member["username"].as_str().unwrap())
        .collect();
    usernames.sort_unstable();
    assert_eq!(usernames, ["alice", "bob"], "{members}");
    let arguments = json!({"group_id": others.to_string()});
    let denied = call(&env, &listed_token, "directory_group_members", arguments).await;
    assert_eq!(denied["isError"], true, "{denied}");
    assert_eq!(denied["content"][0]["text"], "permission denied");

    // A tool the list left out is still refused by its own permission proof.
    let denied = call(&env, &listed_token, "applications_list", json!({})).await;
    assert_eq!(denied["isError"], true, "{denied}");
    assert_eq!(denied["content"][0]["text"], "permission denied");
}
