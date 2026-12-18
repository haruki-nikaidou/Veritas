//! `bookkeeping`: what the `bookkeeping` module needs beyond its migrations
//! and permissions.

use crate::settings;
use anyhow::{Context, bail};
use bookkeeping::entities::db::spend_role::{SPEND_CONTROL_ROLE_NAME, SeedOutcome};
use bookkeeping::services::seed::{RoleSeedService, SeedSpendControlRole};
use clap::Subcommand;
use kanau::processor::Processor;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

#[derive(Debug, clap::Args)]
pub struct Args {
    #[command(flatten)]
    database: settings::Database,
    #[command(subcommand)]
    action: Action,
}

#[derive(Debug, Subcommand)]
enum Action {
    /// Make sure the custom role "Spend control" holds
    /// `bookkeeping.spend_control`, creating the role if needed. Run
    /// `permissions sync` first.
    SeedRole,
}

pub async fn run(args: Args) -> anyhow::Result<()> {
    let pool = args.database.connect().await?;
    match args.action {
        Action::SeedRole => {
            let outcome = RoleSeedService::new(Db::<PgSource, ReadWrite>::new(PgSource::new(pool)))
                .process(SeedSpendControlRole)
                .await
                .context("seeding the role; run `manage-tool permissions sync` first")?;
            let done = match outcome {
                SeedOutcome::Created => "created",
                SeedOutcome::PermissionAttached => "permission attached",
                SeedOutcome::AlreadyPresent => "already present",
                SeedOutcome::NameHeldByOtherRole => bail!(
                    "a role named \"{SPEND_CONTROL_ROLE_NAME}\" exists and is not an organization custom role"
                ),
            };
            println!("role \"{SPEND_CONTROL_ROLE_NAME}\": {done}");
        }
    }
    Ok(())
}
