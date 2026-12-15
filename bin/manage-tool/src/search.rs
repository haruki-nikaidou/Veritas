//! `search`: the Meilisearch indexes. Each is a projection of a module's
//! tables; `app-server` writes documents but never creates an index or
//! changes its settings.

use crate::settings;
use anyhow::Context;
use clap::Subcommand;
use torrent::entities::search;
use wakuwaku::entity::Db;
use wakuwaku::entity::meilisearch::SearchIndex;
use wakuwaku::entity::sqlx::backend::PgSource;

#[derive(Debug, clap::Args)]
pub struct Args {
    #[command(flatten)]
    meilisearch: settings::Meilisearch,
    #[command(subcommand)]
    action: Action,
}

#[derive(Debug, Subcommand)]
enum Action {
    /// Create every module's index and apply its settings.
    Provision,
    /// Refill every index from PostgreSQL and swap it in.
    Rebuild {
        #[command(flatten)]
        database: settings::Database,
    },
}

pub async fn run(args: Args) -> anyhow::Result<()> {
    let meili = args.meilisearch.connect()?;
    let index = search::TorrentIndex::UID;
    match args.action {
        Action::Provision => {
            search::provision(&meili)
                .await
                .with_context(|| format!("applying the settings of index {index}"))?;
            println!("index {index}: settings applied");
        }
        Action::Rebuild { database } => {
            let pg = Db::new(PgSource::new(database.connect().await?));
            let rebuilt = search::rebuild(&pg, &meili)
                .await
                .with_context(|| format!("rebuilding index {index}"))?;
            println!("index {index}: rebuilt, {} documents", rebuilt.documents);
        }
    }
    Ok(())
}
