//! The workers, and the registry they are built from.
//!
//! [`services`] connects the modules to the shared dependencies once. Each
//! worker clones that registry and registers its own components from it:
//!
//! | Worker       | Registers                                  | File          |
//! |--------------|--------------------------------------------|---------------|
//! | [`grpc`]     | each module's `rpc` servers, per class     | `grpc.rs`     |
//! | [`http`]     | the public HTTP endpoints of `rpc` layers  | `http.rs`     |
//! | [`mcp`]      | the MCP endpoint and its OAuth metadata    | `mcp.rs`      |
//! | [`consumer`] | each module's Iggy event hooks, per topic  | `consumer.rs` |
//! | [`cron`]     | each module's `CronJob`s                   | `cron.rs`     |
//!
//! Adding a module: register its services in [`services`] (and [`Services`]),
//! then add one registration call to each worker it has components for.

pub mod consumer;
pub mod cron;
pub mod grpc;
pub mod http;
pub mod mcp;

use crate::dependencies::Dependencies;
use crate::health_check::HealthCheck;
use crate::settings::Settings;
use ai_agent::services::bug_report::BugReportService;
use ai_agent::services::embedding::EmbeddingService;
use ai_agent::services::gateway::ModelGateway;
use ai_agent::services::memory::MemoryService;
use ai_agent::services::provider::ProviderService;
use ai_agent::services::run::AgentService;
use ai_agent::services::settings::SettingsService;
use ai_agent::services::spend::SpendService;
use ai_background_task::services::task::TaskService;
use ai_toolset::{Toolsets, toolset};
use anyhow::{Context, anyhow};
use auth::services::audit::AuditService;
use auth::services::authenticate::Authenticator;
use auth::services::email_code::EmailCodeService;
use auth::services::enrolment::EnrolmentService;
use auth::services::passkey::PasskeyService;
use auth::services::password::PasswordService;
use auth::services::secret::ServiceAccountSecretService;
use auth::services::session::SessionService;
use auth::services::settings::SignInSettingsService;
use auth::services::sign_in::SignInService;
use auth::services::totp::TotpService;
use auth::services::upstream::UpstreamService;
use auth::services::upstream::protocol::ProviderClient;
use auth::services::upstream::provider::UpstreamProviderService;
use base::entities::redis::RedisDb;
use base::services::config::{ConfigLoader, ConfigUpdater};
use bookkeeping::services::account::AccountService;
use bookkeeping::services::category::CategoryService as BookCategoryService;
use bookkeeping::services::currency::CurrencyService;
use bookkeeping::services::institution::InstitutionService;
use bookkeeping::services::investment::InvestmentService;
use bookkeeping::services::recurring::RecurringService;
use bookkeeping::services::share::ShareService;
use bookkeeping::services::statistics::StatisticsService;
use bookkeeping::services::transaction::TransactionService;
use clap::ValueEnum;
use connection::services::application::ApplicationService;
use connection::services::authorization::AuthorizationService;
use connection::services::authorization_code::AuthorizationCodeService;
use connection::services::backchannel::{BackChannelClient, BackChannelLogoutService};
use connection::services::claims::{ClaimsService, NoExtraClaims};
use connection::services::client_secret::ClientSecretService;
use connection::services::forward_auth::ForwardAuthService;
use connection::services::logout::LogoutService;
use connection::services::oidc_metadata::OidcMetadataService;
use connection::services::portal::PortalService;
use connection::services::saml::SamlMetadataService;
use connection::services::saml_certificate::SamlCertificateService;
use connection::services::saml_slo::SamlLogoutService;
use connection::services::saml_sso::SamlSsoService;
use connection::services::signing_key::SigningKeyService;
use connection::services::token::TokenService;
use connection::services::webhook::WebhookService;
use connection::services::webhook::client::WebhookClient;
use home_agent::services::files::FilesService;
use home_agent::services::memory::MemoryBank;
use home_agent::services::mounts::{Directories, SkillFiles};
use home_agent::services::notice::NoticeService;
use home_agent::services::session::SessionService as AgentSessionService;
use home_agent::services::skills::SkillService as HomeSkillService;
use home_agent::services::turn::TurnService;
use home_agent::services::web::WebService;
use home_agent::utils::net::{fetch_client, search_client};
// The worker module above shadows the crate's name in this file.
use ::mcp::services::access::McpAccessService;
use base::events::Publisher;
use mailer::services::delivery::MailDeliveryService;
use mailer::services::mailer::MailerService;
use mailer::services::manage::MailerManageService;
use mailer::utils::secret_key::secret_key_from_env;
use membership::services::access_rule::{AccessRuleService, ResourceAccessService};
use membership::services::authz_cache::{MembershipDb, membership_db};
use membership::services::group::GroupService;
use membership::services::invitation::InvitationService;
use membership::services::join_request::JoinRequestService;
use membership::services::member::MemberService;
use membership::services::query::MembershipQueryService;
use membership::services::resolver::PermissionResolver;
use membership::services::role::RoleService;
use membership::services::service_account::ServiceAccountService;
use membership::services::site::SiteSettingsService;
use notification::services::channel::ChannelKeys;
use notification::services::deliver::NotificationService;
use notification::services::email::EmailChannel;
use notification::services::inbox::{InboxChannel, InboxService};
use notification::services::mail::MailAdminService;
use notification::services::preference::PreferenceService;
use service_storage::scope::{HomeFiles, SessionFiles};
use service_storage::services::backend::BackendService;
use service_storage::services::bucket::Bucket;
use service_storage::services::grant::GrantService;
use service_storage::services::quota::QuotaService;
use service_storage::services::storage::Storage;
use service_storage::services::transfer::TransferService;
use std::sync::Arc;
use stream::services::bucket::PlatformBucket;
use stream::services::bucket_settings::BucketService;
use stream::services::discovery::DiscoveryService;
use stream::services::library::LibraryService;
use stream::services::metadata::{Endpoints, MetadataService};
use stream::services::playback::PlaybackService;
use stream::services::submission::SubmissionService;
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;
use torrent::services::catalog::CatalogService;
use torrent::services::category::CategoryService;
use torrent::services::copy::CopyService;
use torrent::services::hub::AgentHub;
use torrent::services::layout::LayoutService;
use torrent::services::link::AgentLinkService;
use torrent::services::qbittorrent::QbittorrentService;
use torrent::services::site::account::SiteAccountService;
use torrent::services::site::subtitle::SiteSubtitleService;
use torrent::services::site::tracker::SiteTrackerService;
use torrent::services::source::SourceService;
use torrent::services::torrent::TorrentService;
use wakuwaku::ServiceBuilder;
use wakuwaku::entity::meilisearch::MeiliSource;
use wakuwaku::entity::redis::RedisSource;
use wakuwaku::entity::redis::watch_hub::WatchHub;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly, ReadWrite};

/// The workers a process runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Mode {
    /// Serve the gRPC listeners, `api` and `edge`.
    Grpc,
    /// Serve the public HTTP listener: the endpoints an external
    /// specification defines (OIDC, …).
    Http,
    /// Consume Iggy events.
    Consumer,
    /// Run cron jobs.
    Cron,
    /// Serve the MCP listener: the Model Context Protocol endpoint,
    /// protected by OAuth.
    Mcp,
    /// Every worker in one process, for small deployments.
    All,
}

impl Mode {
    const fn runs_grpc(self) -> bool {
        matches!(self, Self::Grpc | Self::All)
    }

    const fn runs_http(self) -> bool {
        matches!(self, Self::Http | Self::All)
    }

    const fn runs_consumer(self) -> bool {
        matches!(self, Self::Consumer | Self::All)
    }

    const fn runs_mcp(self) -> bool {
        matches!(self, Self::Mcp | Self::All)
    }

    const fn runs_cron(self) -> bool {
        matches!(self, Self::Cron | Self::All)
    }
}

/// The type of a [`ServiceBuilder`] holding the listed services, most
/// recently registered first.
macro_rules! registry {
    ($first:ty $(,)?) => { ServiceBuilder<$first> };
    ($last:ty, $($earlier:ty),+ $(,)?) => { ServiceBuilder<$last, registry!($($earlier),+)> };
}

/// The channels notices go out on. Add a channel here; every kind then needs
/// `Render` for it.
pub type Channels = (EmailChannel, InboxChannel);

/// What [`services`] registers, most recent first. Keep it in step with the
/// chain there; the compiler rejects any difference.
pub type Services = registry![
    // home_agent
    TurnService,
    NoticeService,
    AgentSessionService,
    WebService,
    MemoryBank,
    HomeSkillService,
    FilesService,
    Storage<Directories>,
    Storage<SkillFiles>,
    Storage<HomeFiles>,
    Storage<SessionFiles>,
    // ai_background_task
    TaskService,
    // ai_agent
    AgentService,
    EmbeddingService,
    MemoryService,
    SpendService,
    SettingsService,
    ModelGateway,
    ProviderService,
    // ai: every module's toolsets
    Toolsets,
    // ai_agent: what its toolset reads and writes
    BugReportService,
    // stream
    MetadataService,
    DiscoveryService,
    PlaybackService,
    SubmissionService,
    LibraryService,
    BucketService,
    PlatformBucket,
    // bookkeeping
    InvestmentService,
    InstitutionService,
    StatisticsService,
    ShareService,
    RecurringService,
    TransactionService,
    AccountService,
    BookCategoryService,
    CurrencyService,
    // torrent
    SiteSubtitleService,
    SiteTrackerService,
    SiteAccountService,
    LayoutService,
    QbittorrentService,
    TorrentService,
    SourceService,
    CategoryService,
    AgentLinkService,
    CopyService,
    CatalogService,
    AgentHub,
    // service_storage
    GrantService,
    TransferService,
    QuotaService,
    BackendService,
    Bucket,
    // mcp
    McpAccessService,
    // notification
    MailAdminService,
    InboxService,
    PreferenceService,
    NotificationService<Channels>,
    InboxChannel,
    EmailChannel,
    // connection
    WebhookService,
    ForwardAuthService,
    BackChannelLogoutService,
    SamlLogoutService,
    SamlSsoService,
    LogoutService,
    TokenService,
    ClaimsService,
    PortalService,
    AuthorizationService,
    AuthorizationCodeService,
    SamlMetadataService,
    SamlCertificateService,
    OidcMetadataService,
    SigningKeyService,
    ClientSecretService,
    ApplicationService,
    // auth
    SignInSettingsService,
    AuditService,
    UpstreamProviderService,
    UpstreamService,
    EmailCodeService,
    TotpService,
    PasswordService,
    PasskeyService,
    EnrolmentService,
    SignInService,
    Authenticator,
    ServiceAccountSecretService,
    SessionService,
    // membership
    SiteSettingsService,
    JoinRequestService,
    ResourceAccessService,
    AccessRuleService,
    MembershipQueryService,
    InvitationService,
    RoleService,
    GroupService,
    ServiceAccountService,
    MemberService,
    PermissionResolver,
    MembershipDb,
    // mailer
    MailerManageService,
    MailerService,
    MailDeliveryService,
    // base
    ConfigUpdater,
    ConfigLoader,
    // shared dependencies
    WatchHub,
    Db<MeiliSource, ReadWrite>,
    Publisher,
    RedisDb<ReadWrite>,
    Db<PgSource, ReadOnly>,
    Db<PgSource, ReadWrite>,
];

/// Build every module's services from the shared dependencies.
pub fn services(deps: &Dependencies) -> anyhow::Result<Services> {
    // The key of every secret stored encrypted: SMTP credentials, upstream
    // client secrets, webhook secrets, AI provider keys, site cookies, the
    // storage bucket's secret key and the platform bucket's.
    let secret_key = secret_key_from_env()
        .context("reading MAILER_SECRET_KEY")?
        .map(Arc::new);
    let upstream_client = ProviderClient::new().context("building the upstream HTTP client")?;
    let backchannel_client =
        BackChannelClient::new().context("building the back-channel logout HTTP client")?;
    let webhook_client = WebhookClient::new().context("building the webhook HTTP client")?;
    let fetch_client = fetch_client().context("building the home agent's fetch HTTP client")?;
    let search_client = search_client().context("building the home agent's search HTTP client")?;
    let stream_http = stream::services::metadata::http_client()
        .context("building the stream metadata HTTP client")?;
    // `BackendService` takes the key last; the web search backend needs it too.
    let search_key = secret_key.clone();

    let services = ServiceBuilder::new(Db::<PgSource, ReadWrite>::new(PgSource::new(
        deps.pg.clone(),
    )))
    .push(Db::<PgSource, ReadOnly>::new(PgSource::new(
        deps.pg_read.clone(),
    )))
    .push(RedisDb::<ReadWrite>::new(RedisSource::new(
        deps.redis.clone(),
    )))
    .push(deps.publisher.clone())
    .push(Db::<MeiliSource, ReadWrite>::new(MeiliSource::new(
        deps.meili.clone(),
    )))
    .push(deps.watch_hub.clone())
    // base
    .compose_subservice(|s| {
        ConfigLoader::new(
            s.provide::<Db<PgSource, ReadOnly>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        ConfigUpdater::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
        )
    })
    // mailer
    .compose_subservice(|s| {
        MailDeliveryService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<Publisher, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            secret_key.clone(),
        )
    })
    .compose_subservice(|s| {
        MailerService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<Publisher, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        MailerManageService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            secret_key.clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<ConfigUpdater, _>().clone(),
        )
    })
    // membership: writes run through the cache-invalidating handle; the
    // resolver reads the primary, so a reload right after an invalidation
    // never caches a replica's stale grants.
    .compose_subservice(|s| {
        membership_db(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        PermissionResolver::new(
            Db::<PgSource, ReadOnly>::new(PgSource::new(deps.pg.clone())),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        MemberService::new(
            s.provide::<MembershipDb, _>().clone(),
            s.provide::<Publisher, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        ServiceAccountService::new(
            s.provide::<MembershipDb, _>().clone(),
            s.provide::<Publisher, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        GroupService::new(
            s.provide::<MembershipDb, _>().clone(),
            s.provide::<Publisher, _>().clone(),
            s.provide::<PermissionResolver, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        RoleService::new(
            s.provide::<MembershipDb, _>().clone(),
            s.provide::<Publisher, _>().clone(),
            s.provide::<PermissionResolver, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        InvitationService::new(
            s.provide::<MembershipDb, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<Publisher, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<PermissionResolver, _>().clone(),
            s.provide::<GroupService, _>().clone(),
            s.provide::<RoleService, _>().clone(),
        )
    })
    // Reads the primary: hooks look recipients up right after the write
    // that published their event, which a replica may not have yet.
    .compose_subservice(|_| {
        MembershipQueryService::new(Db::<PgSource, ReadOnly>::new(PgSource::new(
            deps.pg.clone(),
        )))
    })
    .compose_subservice(|s| AccessRuleService::new(s.provide::<MembershipDb, _>().clone()))
    .compose_subservice(|s| {
        ResourceAccessService::new(
            s.provide::<MembershipDb, _>().clone(),
            s.provide::<PermissionResolver, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        JoinRequestService::new(
            s.provide::<MembershipDb, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<Publisher, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<PermissionResolver, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        SiteSettingsService::new(
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<ConfigUpdater, _>().clone(),
        )
    })
    // auth
    .compose_subservice(|s| {
        SessionService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<Publisher, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        ServiceAccountSecretService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<Publisher, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        Authenticator::new(
            s.provide::<SessionService, _>().clone(),
            s.provide::<ServiceAccountSecretService, _>().clone(),
            s.provide::<PermissionResolver, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        SignInService::new(
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<Publisher, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<SessionService, _>().clone(),
            s.provide::<MembershipQueryService, _>().clone(),
            s.provide::<PermissionResolver, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        EnrolmentService::new(
            s.provide::<MembershipQueryService, _>().clone(),
            s.provide::<MemberService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        PasskeyService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<SignInService, _>().clone(),
            s.provide::<MembershipQueryService, _>().clone(),
            s.provide::<EnrolmentService, _>().clone(),
            s.provide::<Publisher, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        PasswordService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<Publisher, _>().clone(),
            s.provide::<SessionService, _>().clone(),
            s.provide::<SignInService, _>().clone(),
            s.provide::<EnrolmentService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        TotpService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<SignInService, _>().clone(),
            s.provide::<MembershipQueryService, _>().clone(),
            s.provide::<Publisher, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        EmailCodeService::new(
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<Publisher, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<SignInService, _>().clone(),
            s.provide::<MembershipQueryService, _>().clone(),
            s.provide::<MemberService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        UpstreamService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<SignInService, _>().clone(),
            s.provide::<MembershipQueryService, _>().clone(),
            s.provide::<EnrolmentService, _>().clone(),
            upstream_client,
            secret_key.clone(),
            s.provide::<Publisher, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        UpstreamProviderService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            secret_key.clone(),
            s.provide::<Publisher, _>().clone(),
        )
    })
    .compose_subservice(|s| AuditService::new(s.provide::<Db<PgSource, ReadOnly>, _>().clone()))
    .compose_subservice(|s| {
        SignInSettingsService::new(
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<ConfigUpdater, _>().clone(),
            s.provide::<MembershipQueryService, _>().clone(),
            s.provide::<PermissionResolver, _>().clone(),
        )
    })
    // connection
    .compose_subservice(|s| {
        ApplicationService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<Publisher, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<ResourceAccessService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        ClientSecretService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<Publisher, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        SigningKeyService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        OidcMetadataService::new(
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<SigningKeyService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        SamlCertificateService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        SamlMetadataService::new(
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<SamlCertificateService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        AuthorizationCodeService::new(s.provide::<RedisDb<ReadWrite>, _>().clone())
    })
    .compose_subservice(|s| {
        AuthorizationService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<Authenticator, _>().clone(),
            s.provide::<ResourceAccessService, _>().clone(),
            s.provide::<AuthorizationCodeService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        PortalService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<ResourceAccessService, _>().clone(),
            s.provide::<Publisher, _>().clone(),
        )
    })
    // Replace `NoExtraClaims` with your own `ExtraClaims` to add claims in
    // code.
    .compose_subservice(|s| {
        ClaimsService::new(
            s.provide::<MembershipQueryService, _>().clone(),
            Arc::new(NoExtraClaims),
        )
    })
    .compose_subservice(|s| {
        TokenService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<ClientSecretService, _>().clone(),
            s.provide::<AuthorizationCodeService, _>().clone(),
            s.provide::<SigningKeyService, _>().clone(),
            s.provide::<Authenticator, _>().clone(),
            s.provide::<SessionService, _>().clone(),
            s.provide::<ResourceAccessService, _>().clone(),
            s.provide::<ClaimsService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        LogoutService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<SigningKeyService, _>().clone(),
            s.provide::<Authenticator, _>().clone(),
            s.provide::<SessionService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        SamlSsoService::new(
            s.provide::<Db<PgSource, ReadOnly>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<Authenticator, _>().clone(),
            s.provide::<ResourceAccessService, _>().clone(),
            s.provide::<SamlCertificateService, _>().clone(),
            s.provide::<ClaimsService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        SamlLogoutService::new(
            s.provide::<Db<PgSource, ReadOnly>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<Authenticator, _>().clone(),
            s.provide::<ResourceAccessService, _>().clone(),
            s.provide::<SamlCertificateService, _>().clone(),
            s.provide::<ClaimsService, _>().clone(),
            s.provide::<SessionService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        BackChannelLogoutService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<SigningKeyService, _>().clone(),
            backchannel_client,
        )
    })
    .compose_subservice(|s| {
        ForwardAuthService::new(
            s.provide::<Db<PgSource, ReadOnly>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<SessionService, _>().clone(),
            s.provide::<ResourceAccessService, _>().clone(),
            s.provide::<MembershipQueryService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        WebhookService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<Publisher, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            webhook_client,
            secret_key.clone(),
        )
    })
    // notification
    .compose_subservice(|s| {
        EmailChannel::new(
            s.provide::<MailerService, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
        )
    })
    .compose_subservice(|s| InboxChannel::new(s.provide::<Db<PgSource, ReadWrite>, _>().clone()))
    .compose_subservice(|s| {
        NotificationService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<MembershipQueryService, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            (
                s.provide::<EmailChannel, _>().clone(),
                s.provide::<InboxChannel, _>().clone(),
            ),
        )
    })
    .compose_subservice(|s| {
        PreferenceService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            <Channels as ChannelKeys>::KEYS,
        )
    })
    .compose_subservice(|s| InboxService::new(s.provide::<Db<PgSource, ReadWrite>, _>().clone()))
    .compose_subservice(|s| {
        MailAdminService::new(
            s.provide::<MailerManageService, _>().clone(),
            s.provide::<MailerService, _>().clone(),
            s.provide::<MailDeliveryService, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<ConfigUpdater, _>().clone(),
        )
    })
    // mcp
    .compose_subservice(|s| {
        McpAccessService::new(
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<TokenService, _>().clone(),
            s.provide::<OidcMetadataService, _>().clone(),
        )
    })
    // service_storage
    .compose_subservice(|s| {
        Bucket::configured(
            s.provide::<Db<PgSource, ReadOnly>, _>().clone(),
            secret_key.clone(),
        )
    })
    .compose_subservice(|s| {
        BackendService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            secret_key.clone(),
        )
    })
    .compose_subservice(|s| {
        QuotaService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<ConfigUpdater, _>().clone(),
            s.provide::<MembershipQueryService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        TransferService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<Bucket, _>().clone(),
            s.provide::<QuotaService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        GrantService::new(
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<Publisher, _>().clone(),
        )
    })
    // torrent
    .compose_subservice(|_| AgentHub::new())
    .compose_subservice(|s| {
        CatalogService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<Db<MeiliSource, ReadWrite>, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        CopyService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<AgentHub, _>().clone(),
            s.provide::<GrantService, _>().clone(),
            s.provide::<TransferService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        AgentLinkService::new(
            s.provide::<AgentHub, _>().clone(),
            s.provide::<CatalogService, _>().clone(),
            s.provide::<CopyService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        CategoryService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<CatalogService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        SourceService::new(
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<ConfigUpdater, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        TorrentService::new(
            s.provide::<AgentHub, _>().clone(),
            s.provide::<CatalogService, _>().clone(),
        )
    })
    .compose_subservice(|s| QbittorrentService::new(s.provide::<AgentHub, _>().clone()))
    .compose_subservice(|s| LayoutService::new(s.provide::<Db<PgSource, ReadWrite>, _>().clone()))
    .compose_subservice(|s| {
        SiteAccountService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            secret_key.clone(),
        )
    })
    .compose_subservice(|s| {
        SiteTrackerService::new(
            s.provide::<SiteAccountService, _>().clone(),
            s.provide::<TorrentService, _>().clone(),
        )
    })
    .compose_subservice(|s| SiteSubtitleService::new(s.provide::<SiteAccountService, _>().clone()))
    // bookkeeping
    .compose_subservice(|s| CurrencyService::new(s.provide::<Db<PgSource, ReadWrite>, _>().clone()))
    .compose_subservice(|s| {
        BookCategoryService::new(s.provide::<Db<PgSource, ReadWrite>, _>().clone())
    })
    .compose_subservice(|s| {
        AccountService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<MembershipQueryService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        TransactionService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<MembershipQueryService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        RecurringService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<MembershipQueryService, _>().clone(),
            s.provide::<TransactionService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        ShareService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<AccountService, _>().clone(),
            s.provide::<TransactionService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        StatisticsService::new(s.provide::<Db<PgSource, ReadWrite>, _>().clone())
    })
    .compose_subservice(|s| {
        InstitutionService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<MembershipQueryService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        InvestmentService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<MembershipQueryService, _>().clone(),
        )
    })
    // stream
    .compose_subservice(|s| {
        PlatformBucket::configured(
            s.provide::<Db<PgSource, ReadOnly>, _>().clone(),
            secret_key.clone(),
        )
    })
    .compose_subservice(|s| {
        BucketService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            secret_key.clone(),
        )
    })
    .compose_subservice(|s| {
        LibraryService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<PlatformBucket, _>().clone(),
            s.provide::<GrantService, _>().clone(),
            s.provide::<TransferService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        SubmissionService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<PlatformBucket, _>().clone(),
            s.provide::<GrantService, _>().clone(),
            s.provide::<TransferService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        PlaybackService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<PlatformBucket, _>().clone(),
        )
    })
    .compose_subservice(|s| DiscoveryService::new(s.provide::<Db<PgSource, ReadOnly>, _>().clone()))
    .compose_subservice(|s| {
        MetadataService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            secret_key.clone(),
            stream_http.clone(),
            Endpoints::default(),
            s.provide::<LibraryService, _>().clone(),
        )
    })
    // ai_agent: what its toolset reads and writes
    .compose_subservice(|s| {
        BugReportService::new(s.provide::<Db<PgSource, ReadWrite>, _>().clone())
    })
    // ai: what the MCP endpoint and agents' scripts offer a model. A module's
    // toolsets join here.
    .compose_subservice(|s| {
        let resolver = s.provide::<PermissionResolver, _>().clone();
        Toolsets::new(vec![
            // membership
            toolset(membership::ai::Directory::new(
                s.provide::<MemberService, _>().clone(),
                s.provide::<GroupService, _>().clone(),
                resolver.clone(),
            )),
            toolset(membership::ai::Permissions::new(
                s.provide::<RoleService, _>().clone(),
                resolver.clone(),
            )),
            // connection
            toolset(connection::ai::Applications::new(
                s.provide::<ApplicationService, _>().clone(),
                s.provide::<ClientSecretService, _>().clone(),
                resolver.clone(),
            )),
            // torrent
            toolset(torrent::ai::Torrents::new(
                s.provide::<TorrentService, _>().clone(),
                s.provide::<CategoryService, _>().clone(),
                s.provide::<SourceService, _>().clone(),
                s.provide::<CopyService, _>().clone(),
                resolver.clone(),
            )),
            // bookkeeping
            toolset(bookkeeping::ai::Books::new(
                s.provide::<AccountService, _>().clone(),
                s.provide::<BookCategoryService, _>().clone(),
                s.provide::<CurrencyService, _>().clone(),
                s.provide::<TransactionService, _>().clone(),
                s.provide::<RecurringService, _>().clone(),
                resolver.clone(),
            )),
            // stream
            toolset(stream::ai::Stream::new(
                s.provide::<LibraryService, _>().clone(),
                s.provide::<SubmissionService, _>().clone(),
                s.provide::<MetadataService, _>().clone(),
                resolver.clone(),
            )),
            // ai_agent
            toolset(ai_agent::ai::Bugs::new(
                s.provide::<BugReportService, _>().clone(),
                resolver,
            )),
        ])
    })
    // ai_agent
    .compose_subservice(|s| {
        ProviderService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            secret_key.clone(),
        )
    })
    .compose_subservice(|s| {
        ModelGateway::new(
            s.provide::<Db<PgSource, ReadOnly>, _>().clone(),
            secret_key.clone(),
        )
    })
    .compose_subservice(|s| {
        SettingsService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<ConfigUpdater, _>().clone(),
            secret_key.clone(),
        )
    })
    .compose_subservice(|s| {
        SpendService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<ConfigUpdater, _>().clone(),
            s.provide::<MembershipQueryService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        MemoryService::new(
            s.provide::<Db<PgSource, ReadOnly>, _>().clone(),
            secret_key.clone(),
        )
    })
    .compose_subservice(|s| {
        EmbeddingService::new(
            s.provide::<Db<PgSource, ReadOnly>, _>().clone(),
            secret_key,
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<SpendService, _>().clone(),
            s.provide::<Publisher, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        AgentService::new(
            s.provide::<Publisher, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<ModelGateway, _>().clone(),
            s.provide::<SpendService, _>().clone(),
            s.provide::<Toolsets, _>().clone(),
        )
    })
    // ai_background_task
    .compose_subservice(|s| {
        TaskService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<GrantService, _>().clone(),
            s.provide::<TransferService, _>().clone(),
        )
    })
    // home_agent
    .compose_subservice(|s| {
        Storage::<SessionFiles>::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<Bucket, _>().clone(),
            s.provide::<QuotaService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        Storage::<HomeFiles>::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<Bucket, _>().clone(),
            s.provide::<QuotaService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        Storage::<SkillFiles>::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<Bucket, _>().clone(),
            s.provide::<QuotaService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        Storage::<Directories>::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<Bucket, _>().clone(),
            s.provide::<QuotaService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        FilesService::new(
            s.provide::<Db<PgSource, ReadOnly>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<Storage<SessionFiles>, _>().clone(),
            s.provide::<Storage<HomeFiles>, _>().clone(),
            s.provide::<Storage<SkillFiles>, _>().clone(),
            s.provide::<Storage<Directories>, _>().clone(),
            s.provide::<GrantService, _>().clone(),
            s.provide::<TransferService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        HomeSkillService::new(
            s.provide::<FilesService, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        MemoryBank::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<EmbeddingService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        WebService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            search_key,
            fetch_client,
            search_client,
        )
    })
    .compose_subservice(|s| {
        AgentSessionService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<AgentService, _>().clone(),
            s.provide::<Toolsets, _>().clone(),
            s.provide::<FilesService, _>().clone(),
            s.provide::<WebService, _>().clone(),
            s.provide::<TaskService, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        NoticeService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<Authenticator, _>().clone(),
            s.provide::<PermissionResolver, _>().clone(),
        )
    })
    .compose_subservice(|s| {
        TurnService::new(
            s.provide::<Db<PgSource, ReadWrite>, _>().clone(),
            s.provide::<RedisDb<ReadWrite>, _>().clone(),
            s.provide::<WatchHub, _>().clone(),
            s.provide::<ConfigLoader, _>().clone(),
            s.provide::<AgentService, _>().clone(),
            s.provide::<MemoryService, _>().clone(),
            s.provide::<MemoryBank, _>().clone(),
            s.provide::<FilesService, _>().clone(),
            s.provide::<HomeSkillService, _>().clone(),
            s.provide::<WebService, _>().clone(),
            s.provide::<TaskService, _>().clone(),
            s.provide::<NoticeService, _>().clone(),
            s.provide::<Publisher, _>().clone(),
        )
    });
    Ok(services)
}

/// Start the workers of `settings.mode`, run until `shutdown` is cancelled
/// (or a server fails), then stop them within the shutdown timeout.
pub async fn run(
    settings: &Settings,
    deps: &Dependencies,
    health: &HealthCheck,
    shutdown: CancellationToken,
) -> anyhow::Result<()> {
    let services = services(deps)?;
    let mode = settings.mode;

    let cron = mode.runs_cron().then(|| cron::start(&services));
    let consumers = if mode.runs_consumer() {
        consumer::start(&services, deps, settings).await?
    } else {
        Vec::new()
    };
    let mut servers: JoinSet<anyhow::Result<()>> = JoinSet::new();
    if mode.runs_grpc() {
        servers.spawn(grpc::serve(&services, settings, health, shutdown.clone())?);
    }
    if mode.runs_http() {
        servers.spawn(http::serve(&services, settings, shutdown.clone()).await?);
    }
    if mode.runs_mcp() {
        servers.spawn(mcp::serve(&services, settings, shutdown.clone()).await?);
    }
    tokio::spawn(health.clone().watch(shutdown.clone()));
    tracing::info!(?mode, "workers started");

    // A server only stops by itself when it fails.
    let failure = if servers.is_empty() {
        shutdown.cancelled().await;
        None
    } else {
        tokio::select! {
            () = shutdown.cancelled() => None,
            Some(result) = servers.join_next() => Some(match result {
                Ok(Ok(())) => anyhow!("a server stopped"),
                Ok(Err(error)) => error,
                Err(error) => anyhow::Error::new(error).context("a server task failed"),
            }),
        }
    };
    shutdown.cancel();

    tracing::info!("stopping workers");
    let stop = async {
        let mut stopping = JoinSet::new();
        for runtime in consumers {
            stopping.spawn(runtime.shutdown());
        }
        if let Some(runtime) = cron {
            stopping.spawn(runtime.shutdown());
        }
        // The remaining servers stop through the cancelled token.
        let servers = async {
            let mut first_error = None;
            while let Some(result) = servers.join_next().await {
                let result = match result {
                    Ok(result) => result,
                    Err(error) => Err(anyhow::Error::new(error)),
                };
                if let Err(error) = result
                    && first_error.is_none()
                {
                    first_error = Some(error.context("a server failed to stop"));
                }
            }
            first_error.map_or(Ok(()), Err)
        };
        let (servers, ()) = tokio::join!(servers, async {
            while stopping.join_next().await.is_some() {}
        });
        servers
    };
    let stopped = match tokio::time::timeout(settings.shutdown_timeout(), stop).await {
        Ok(result) => result,
        Err(_) => {
            tracing::warn!(
                timeout = ?settings.shutdown_timeout(),
                "workers did not stop in time; cancelling the work in flight"
            );
            Ok(())
        }
    };
    match failure {
        Some(error) => Err(error),
        None => stopped,
    }
}
