//! The Iggy consumer worker: drives each module's event hooks.
//!
//! One consumer per topic: every handler of a topic is registered in the
//! same `iggy_consumer` chain, whose consumer is named after the topic.
//!
//! A topic's partitions are split between the consumer replicas
//! (`CONSUMER_SHARD` of `CONSUMER_SHARDS`), so each partition is consumed by
//! exactly one replica and its offsets are stored under one consumer name.
//!
//! An event arrives as [`Traced`], and [`Continue`] runs its handler in the
//! trace it was published in.

use super::{Channels, Services};
use crate::dependencies::Dependencies;
use crate::settings::Settings;
use ai_agent::events::usage::UsageRecorded;
use ai_agent::hooks::usage::RecordUsageHandler;
use anyhow::{Context, bail};
use auth::events::credential::PasswordChanged;
use auth::events::email_code::EmailCodeIssued;
use auth::events::session::SessionRevoked;
use auth::events::sign_in::IdentifierLocked;
use auth::hooks::member_lifecycle::MemberLifecycleHook;
use auth::services::session::SessionService;
use base::events::Traced;
use base::events::audit::AuditRecorded;
use base::hooks::audit::AuditLogger;
use base::hooks::{Both, Continue, Ignore};
use connection::events::webhook::WebhookEndpointDisabled;
use connection::hooks::logout::BackChannelLogoutHook;
use connection::hooks::webhook::WebhookFanOut;
use connection::services::webhook::WebhookService;
use home_agent::events::turn::UnattendedTurnEnded;
use home_agent::hooks::unattended::NotifyUnattendedTurn;
use home_agent::hooks::work::QueueWorkNotice;
use home_agent::services::files::FilesService;
use home_agent::services::notice::NoticeService;
use home_agent::services::turn::TurnService;
use mailer::events::outbound::EmailQueued;
use mailer::hooks::delivery::DeliverQueuedMail;
use membership::events::grant::{GrantAdded, GrantChanged, GrantExpiring, GrantRemoved};
use membership::events::group::{
    GroupCreated, GroupDeleted, GroupMemberAdded, GroupMemberRemoved, GroupMembershipChanged,
    GroupMoved, GroupUpdated, JoinRequestDecided, JoinRequestSubmitted, MembershipExpiring,
};
use membership::events::invitation::InvitationIssued;
use membership::events::member::{
    MemberActivated, MemberCreated, MemberDeleted, MemberPurged, MemberReinstated, MemberRestored,
    MemberSuspended, MemberUpdated,
};
use membership::services::query::MembershipQueryService;
use notification::hooks::email_code_issued::NotifyEmailCodeIssued;
use notification::hooks::grant_expiring::NotifyGrantExpiring;
use notification::hooks::invitation_issued::NotifyInvitationIssued;
use notification::hooks::join_request_decided::NotifyJoinRequestDecided;
use notification::hooks::join_request_submitted::NotifyJoinRequestSubmitted;
use notification::hooks::membership_expiring::NotifyMembershipExpiring;
use notification::hooks::password_changed::NotifyPasswordChanged;
use notification::hooks::sign_in_locked::NotifySignInLocked;
use notification::hooks::webhook_endpoint_disabled::NotifyWebhookEndpointDisabled;
use notification::services::deliver::NotificationService;
use service_storage::events::work::WorkEnded;
use service_storage::hooks::purge::PurgeMemberObjects;
use service_storage::services::bucket::Bucket;
use std::sync::Arc;
use wakuwaku::ServiceCreation;
use wakuwaku::deps::iggy::prelude::{Identifier, IggyClient, TopicClient};
use wakuwaku::iggy::{ConsumerConfig, ConsumerRuntime, Event, PartitionKey};

/// Start one consumer per topic that has partitions for this replica.
pub async fn start(
    services: &Services,
    deps: &Dependencies,
    settings: &Settings,
) -> anyhow::Result<Vec<ConsumerRuntime>> {
    let topics = Topics::new(&deps.iggy, settings)?;
    let mut runtimes = Vec::new();

    // base_audit: `base` writes the audit log.
    if let Some(config) = topics.config::<AuditRecorded>().await? {
        let (_, runtime) = services
            .clone()
            .iggy_consumer::<Continue<AuditLogger>, Traced<AuditRecorded>, _>()
            .start(deps.iggy.clone(), config)
            .await?;
        runtimes.push(runtime);
    }

    // ai_agent_usage: `ai_agent` counts the usage of model calls.
    if let Some(config) = topics.config::<UsageRecorded>().await? {
        let (_, runtime) = services
            .clone()
            .iggy_consumer::<Continue<RecordUsageHandler>, Traced<UsageRecorded>, _>()
            .start(deps.iggy.clone(), config)
            .await?;
        runtimes.push(runtime);
    }

    // mailer
    if let Some(config) = topics.config::<EmailQueued>().await? {
        let (_, runtime) = services
            .clone()
            .iggy_consumer::<Continue<DeliverQueuedMail>, Traced<EmailQueued>, _>()
            .start(deps.iggy.clone(), config)
            .await?;
        runtimes.push(runtime);
    }

    // membership_member: `auth` ends a member's sessions when it is suspended
    // or deleted, and `connection` queues every event for the webhook
    // endpoints subscribed to it. The `auth` hook runs first, so a failed
    // webhook queueing only ends the sessions again. `service_storage`
    // deletes a purged member's objects first: deleting them again is
    // harmless.
    if let Some(config) = topics.config::<MemberSuspended>().await? {
        let (_, runtime) = services
            .clone()
            .compose_iggy_consumer::<_, Traced<MemberSuspended>>(|s| {
                Arc::new(Continue(Both(
                    MemberLifecycleHook::create_service(s.provide::<SessionService, _>().clone()),
                    WebhookFanOut::create_service(s.provide::<WebhookService, _>().clone()),
                )))
            })
            .compose_iggy_consumer::<_, Traced<MemberDeleted>>(|s| {
                Arc::new(Continue(Both(
                    MemberLifecycleHook::create_service(s.provide::<SessionService, _>().clone()),
                    WebhookFanOut::create_service(s.provide::<WebhookService, _>().clone()),
                )))
            })
            .iggy_consumer::<Continue<WebhookFanOut>, Traced<MemberCreated>, _>()
            .iggy_consumer::<Continue<WebhookFanOut>, Traced<MemberActivated>, _>()
            .iggy_consumer::<Continue<WebhookFanOut>, Traced<MemberUpdated>, _>()
            .iggy_consumer::<Continue<WebhookFanOut>, Traced<MemberReinstated>, _>()
            .iggy_consumer::<Continue<WebhookFanOut>, Traced<MemberRestored>, _>()
            .compose_iggy_consumer::<_, Traced<MemberPurged>>(|s| {
                Arc::new(Continue(Both(
                    PurgeMemberObjects::create_service(s.provide::<Bucket, _>().clone()),
                    WebhookFanOut::create_service(s.provide::<WebhookService, _>().clone()),
                )))
            })
            .start(deps.iggy.clone(), config)
            .await?;
        runtimes.push(runtime);
    }

    // membership_invitation: `notification` mails an individual invitation
    // to the address its creator gave.
    if let Some(config) = topics.config::<InvitationIssued>().await? {
        let (_, runtime) = services
            .clone()
            .iggy_consumer::<Continue<NotifyInvitationIssued<Channels>>, Traced<InvitationIssued>, _>()
            .start(deps.iggy.clone(), config)
            .await?;
        runtimes.push(runtime);
    }

    // membership_group: `notification` tells a member whose membership ends
    // soon, the approvers of a join request, and the member how it closed;
    // `connection` queues the membership changes for the webhook endpoints
    // subscribed to them.
    if let Some(config) = topics.config::<MembershipExpiring>().await? {
        let (_, runtime) = services
            .clone()
            .iggy_consumer::<Continue<NotifyMembershipExpiring<Channels>>, Traced<MembershipExpiring>, _>()
            .iggy_consumer::<Continue<NotifyJoinRequestDecided<Channels>>, Traced<JoinRequestDecided>, _>()
            .compose_iggy_consumer::<_, Traced<JoinRequestSubmitted>>(|s| {
                Arc::new(Continue(NotifyJoinRequestSubmitted::new(
                    s.provide::<NotificationService<Channels>, _>().clone(),
                    s.provide::<MembershipQueryService, _>().clone(),
                )))
            })
            .compose_iggy_consumer::<_, Traced<GroupCreated>>(|_| Arc::new(Ignore))
            .compose_iggy_consumer::<_, Traced<GroupUpdated>>(|_| Arc::new(Ignore))
            .compose_iggy_consumer::<_, Traced<GroupMoved>>(|_| Arc::new(Ignore))
            .compose_iggy_consumer::<_, Traced<GroupDeleted>>(|_| Arc::new(Ignore))
            .iggy_consumer::<Continue<WebhookFanOut>, Traced<GroupMemberAdded>, _>()
            .iggy_consumer::<Continue<WebhookFanOut>, Traced<GroupMembershipChanged>, _>()
            .iggy_consumer::<Continue<WebhookFanOut>, Traced<GroupMemberRemoved>, _>()
            .start(deps.iggy.clone(), config)
            .await?;
        runtimes.push(runtime);
    }

    // membership_grant: `notification` tells a member whose role ends soon;
    // `connection` queues the grant changes for the webhook endpoints
    // subscribed to them.
    if let Some(config) = topics.config::<GrantExpiring>().await? {
        let (_, runtime) = services
            .clone()
            .iggy_consumer::<Continue<NotifyGrantExpiring<Channels>>, Traced<GrantExpiring>, _>()
            .iggy_consumer::<Continue<WebhookFanOut>, Traced<GrantAdded>, _>()
            .iggy_consumer::<Continue<WebhookFanOut>, Traced<GrantChanged>, _>()
            .iggy_consumer::<Continue<WebhookFanOut>, Traced<GrantRemoved>, _>()
            .start(deps.iggy.clone(), config)
            .await?;
        runtimes.push(runtime);
    }

    // auth_sign_in: `notification` tells a member whose identifier was
    // locked.
    if let Some(config) = topics.config::<IdentifierLocked>().await? {
        let (_, runtime) = services
            .clone()
            .iggy_consumer::<Continue<NotifySignInLocked<Channels>>, Traced<IdentifierLocked>, _>()
            .start(deps.iggy.clone(), config)
            .await?;
        runtimes.push(runtime);
    }

    // auth_credential: `notification` tells a member who set a password.
    if let Some(config) = topics.config::<PasswordChanged>().await? {
        let (_, runtime) = services
            .clone()
            .iggy_consumer::<Continue<NotifyPasswordChanged<Channels>>, Traced<PasswordChanged>, _>(
            )
            .start(deps.iggy.clone(), config)
            .await?;
        runtimes.push(runtime);
    }

    // auth_email_code: `notification` mails a member the code it asked for.
    if let Some(config) = topics.config::<EmailCodeIssued>().await? {
        let (_, runtime) = services
            .clone()
            .iggy_consumer::<Continue<NotifyEmailCodeIssued<Channels>>, Traced<EmailCodeIssued>, _>(
            )
            .start(deps.iggy.clone(), config)
            .await?;
        runtimes.push(runtime);
    }

    // auth_session: `connection` sends back-channel logout tokens to the
    // applications a session signed in to.
    if let Some(config) = topics.config::<SessionRevoked>().await? {
        let (_, runtime) = services
            .clone()
            .iggy_consumer::<Continue<BackChannelLogoutHook>, Traced<SessionRevoked>, _>()
            .start(deps.iggy.clone(), config)
            .await?;
        runtimes.push(runtime);
    }

    // connection_webhook: `notification` tells the administrators that
    // failing deliveries disabled a webhook endpoint.
    if let Some(config) = topics.config::<WebhookEndpointDisabled>().await? {
        let (_, runtime) = services
            .clone()
            .compose_iggy_consumer::<_, Traced<WebhookEndpointDisabled>>(|s| {
                Arc::new(Continue(NotifyWebhookEndpointDisabled::new(
                    s.provide::<NotificationService<Channels>, _>().clone(),
                    s.provide::<MembershipQueryService, _>().clone(),
                )))
            })
            .start(deps.iggy.clone(), config)
            .await?;
        runtimes.push(runtime);
    }

    // service_storage_work: `home_agent` tells a conversation's agent that a
    // copy or task it started ended.
    if let Some(config) = topics.config::<WorkEnded>().await? {
        let (_, runtime) = services
            .clone()
            .compose_iggy_consumer::<_, Traced<WorkEnded>>(|s| {
                Arc::new(Continue(QueueWorkNotice::new(
                    s.provide::<NoticeService, _>().clone(),
                    s.provide::<TurnService, _>().clone(),
                    s.provide::<FilesService, _>().clone(),
                )))
            })
            .start(deps.iggy.clone(), config)
            .await?;
        runtimes.push(runtime);
    }

    // home_agent_turn: `home_agent` tells a member their assistant worked
    // while they were away.
    if let Some(config) = topics.config::<UnattendedTurnEnded>().await? {
        let (_, runtime) = services
            .clone()
            .iggy_consumer::<Continue<NotifyUnattendedTurn<Channels>>, Traced<UnattendedTurnEnded>, _>()
            .start(deps.iggy.clone(), config)
            .await?;
        runtimes.push(runtime);
    }

    tracing::info!(consumers = runtimes.len(), "consumer worker started");
    Ok(runtimes)
}

/// Looks up the partitions of a topic that fall to this replica.
struct Topics<'a> {
    client: &'a IggyClient,
    stream: &'a str,
    shard: u32,
    shards: u32,
}

impl<'a> Topics<'a> {
    fn new(client: &'a IggyClient, settings: &'a Settings) -> anyhow::Result<Self> {
        let (shard, shards) = (settings.consumer_shard, settings.consumer_shards);
        if shard >= shards {
            bail!("CONSUMER_SHARD ({shard}) must be less than CONSUMER_SHARDS ({shards})");
        }
        Ok(Self {
            client,
            stream: &settings.iggy_stream,
            shard,
            shards,
        })
    }

    /// The configuration of the consumer of `E`'s topic, or `None` when no
    /// partition of it falls to this replica.
    async fn config<E: Event>(&self) -> anyhow::Result<Option<ConsumerConfig>> {
        let topic = <E::Key as PartitionKey>::SUPER_PARTITION_NAME.0;
        let details = self
            .client
            .get_topic(&Identifier::named(self.stream)?, &Identifier::named(topic)?)
            .await
            .with_context(|| format!("reading Iggy topic {}/{topic}", self.stream))?
            .with_context(|| {
                format!(
                    "Iggy topic {}/{topic} does not exist; provision it with manage-tool",
                    self.stream
                )
            })?;
        let partitions: Vec<u32> = details
            .partitions
            .iter()
            .map(|partition| partition.id)
            .filter(|id| id.checked_rem(self.shards) == Some(self.shard))
            .collect();
        if partitions.is_empty() {
            tracing::warn!(
                topic,
                "no partition of this topic falls to this consumer shard"
            );
            return Ok(None);
        }
        tracing::info!(topic, ?partitions, "consuming");
        Ok(Some(ConsumerConfig::new(self.stream, topic, partitions)))
    }
}
