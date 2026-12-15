//! Connection settings, read from flags or the environment. Their names and
//! defaults match `app-server`'s, so both read the same environment.

use anyhow::Context;
use base::entities::redis::RedisDb;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use std::sync::Arc;
use std::time::Duration;
use wakuwaku::deps::iggy::prelude::{Client, IggyClient};
use wakuwaku::deps::meilisearch_sdk::client::Client as MeiliClient;
use wakuwaku::entity::meilisearch::MeiliSource;
use wakuwaku::entity::redis::RedisSource;
use wakuwaku::entity::{Db, ReadWrite};
use wakuwaku::iggy::Publisher;

#[derive(Debug, clap::Args)]
pub struct Database {
    /// PostgreSQL primary.
    #[arg(long, env = "DATABASE_URL", hide_env_values = true)]
    pub database_url: String,
}

impl Database {
    /// One connection: every command runs its statements one after another.
    pub async fn connect(&self) -> anyhow::Result<PgPool> {
        PgPoolOptions::new()
            .max_connections(1)
            .connect(&self.database_url)
            .await
            .context("connecting to PostgreSQL (DATABASE_URL)")
    }
}

#[derive(Debug, clap::Args)]
pub struct Redis {
    /// Redis, e.g. `redis://127.0.0.1:6379`.
    #[arg(long, env = "REDIS_URL", hide_env_values = true)]
    pub redis_url: String,
}

impl Redis {
    pub async fn connect(&self) -> anyhow::Result<RedisDb<ReadWrite>> {
        let connection = redis::Client::open(self.redis_url.as_str())
            .context("parsing REDIS_URL")?
            .get_connection_manager()
            .await
            .context("connecting to Redis (REDIS_URL)")?;
        Ok(RedisDb::new(RedisSource::new(connection)))
    }
}

#[derive(Debug, clap::Args)]
pub struct Iggy {
    /// Iggy connection string with credentials, e.g.
    /// `iggy://iggy:iggy@127.0.0.1:8090`.
    #[arg(long, env = "IGGY_URL", hide_env_values = true)]
    pub iggy_url: String,

    /// Iggy stream holding every topic of the application.
    #[arg(long, env = "IGGY_STREAM", default_value = "airi")]
    pub iggy_stream: String,
}

impl Iggy {
    /// The client retries a refused connection without limit unless `IGGY_URL`
    /// sets `reconnection_retries`; a command gives up after this long.
    const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

    pub async fn connect(&self) -> anyhow::Result<IggyClient> {
        let client =
            IggyClient::from_connection_string(&self.iggy_url).context("parsing IGGY_URL")?;
        tokio::time::timeout(Self::CONNECT_TIMEOUT, client.connect())
            .await
            .context("timed out connecting to Iggy (IGGY_URL)")?
            .context("connecting to Iggy (IGGY_URL)")?;
        Ok(client)
    }

    /// A publisher to `IGGY_STREAM`, for commands that publish events.
    pub async fn publisher(&self) -> anyhow::Result<Publisher> {
        let client = self.connect().await?;
        Publisher::new(Arc::new(client), &self.iggy_stream).context("parsing IGGY_STREAM")
    }
}

#[derive(Debug, clap::Args)]
pub struct Meilisearch {
    /// Meilisearch, e.g. `http://127.0.0.1:7700`.
    #[arg(long, env = "MEILISEARCH_URL")]
    pub meilisearch_url: String,

    /// An API key that may create, swap and delete indexes, change settings,
    /// write documents and read tasks.
    #[arg(long, env = "MEILISEARCH_API_KEY", hide_env_values = true)]
    pub meilisearch_api_key: Option<String>,
}

impl Meilisearch {
    /// Does not connect until used.
    pub fn connect(&self) -> anyhow::Result<Db<MeiliSource, ReadWrite>> {
        let client = MeiliClient::new(
            self.meilisearch_url.as_str(),
            self.meilisearch_api_key.as_deref(),
        )
        .context("building the Meilisearch client (MEILISEARCH_URL)")?;
        Ok(Db::new(MeiliSource::new(client)))
    }
}
