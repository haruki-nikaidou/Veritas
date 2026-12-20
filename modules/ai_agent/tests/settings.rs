//! The agent settings: an embedding model must be offered by its provider.

mod common;

use ai_agent::config::{AgentConfig, EmbeddingConfig};
use ai_agent::error::Error;
use ai_agent::services::provider::{CreateProvider, ProviderService};
use ai_agent::services::settings::{SettingsService, UpdateAgentSettings};
use ai_agent::services::{ManageGuard, ManageRule};
use base::services::config::{ConfigLoader, ConfigUpdater};
use common::{caller, make_root, member, pg, redis, sync_permissions};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::resolver::PermissionResolver;
use rebac::{Action, Organization};
use sqlx::PgPool;
use std::sync::Arc;
use type_safe_data::encryption::Key256;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadOnly};
use wakuwaku::proof::{CheckOrder, prove};

struct Env {
    providers: ProviderService,
    settings: SettingsService,
    resolver: PermissionResolver,
    root: MemberId,
}

async fn env(pool: PgPool) -> Env {
    let redis = redis().await;
    sync_permissions(&pool, redis.clone()).await;
    let key = Some(Arc::new(Key256::from([7; 32])));
    let read_only = Db::<PgSource, ReadOnly>::new(PgSource::new(pool.clone()));
    let root = member(&pool, "root").await;
    make_root(&pool, root).await;
    Env {
        providers: ProviderService::new(pg(&pool), key.clone()),
        settings: SettingsService::new(
            pg(&pool),
            ConfigLoader::new(read_only.clone(), redis.clone()),
            ConfigUpdater::new(pg(&pool), redis.clone()),
            key,
        ),
        resolver: PermissionResolver::new(read_only, redis),
        root,
    }
}

impl Env {
    async fn guard(&self) -> ManageGuard {
        prove::<_, ManageRule>(
            Action::new(caller(self.root), Organization),
            &self.resolver,
            CheckOrder::Sequential,
        )
        .await
        .unwrap()
    }

    async fn provider(&self, vendor: &str) -> Uuid {
        let guard = self.guard().await;
        self.providers
            .process(CreateProvider {
                guard,
                vendor: vendor.into(),
                base_url: None,
                api_key: "sk-test".into(),
            })
            .await
            .unwrap()
            .id
            .0
    }

    async fn embed_with(&self, provider: Uuid) -> Result<AgentConfig, Error> {
        let guard = self.guard().await;
        self.settings
            .process(UpdateAgentSettings {
                guard,
                value: AgentConfig {
                    embedding: Some(EmbeddingConfig {
                        provider,
                        model: "text-embedding-3-small".into(),
                        dimensions: Some(512),
                        input_price: 20_000,
                    }),
                    ..AgentConfig::default()
                },
            })
            .await
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_embedding_model_needs_a_provider_that_embeds(pool: PgPool) {
    let env = env(pool).await;
    let anthropic = env.provider("anthropic").await;
    let openai = env.provider("openai").await;
    assert!(matches!(
        env.embed_with(anthropic).await,
        Err(Error::Internal(base::Error::InvalidInput))
    ));
    assert!(matches!(
        env.embed_with(Uuid::now_v7()).await,
        Err(Error::Internal(base::Error::InvalidInput))
    ));
    let saved = env.embed_with(openai).await.unwrap();
    assert_eq!(
        saved.embedding.map(|embedding| embedding.provider),
        Some(openai)
    );
}
