//! `RoleSeedService`: what `manage-tool bookkeeping seed-role` does.

use crate::entities::db::spend_role::{EnsureSpendControlRole, SeedOutcome};
use crate::error::{Error, foreign_key};
use kanau::processor::Processor;
use membership::entities::db::role::RoleId;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// Gives the "Spend control" role `bookkeeping.spend_control`. Unguarded:
/// for `manage-tool` only, which an operator runs with the database's
/// credentials.
#[derive(Clone)]
pub struct RoleSeedService {
    db: Db<PgSource, ReadWrite>,
}

impl RoleSeedService {
    pub const fn new(db: Db<PgSource, ReadWrite>) -> Self {
        Self { db }
    }
}

/// Make sure the organization custom role "Spend control" exists and holds
/// `bookkeeping.spend_control`. `InvalidInput` while the permission is not
/// synced (`manage-tool permissions sync`).
pub struct SeedSpendControlRole;

impl Processor<SeedSpendControlRole> for RoleSeedService {
    type Output = SeedOutcome;
    type Error = Error;

    #[tracing::instrument(name = "Service:SeedSpendControlRole", skip_all, err)]
    async fn process(&self, _: SeedSpendControlRole) -> Result<SeedOutcome, Error> {
        self.db
            .process(EnsureSpendControlRole {
                id: RoleId::generate(),
            })
            .await
            .map_err(|error| foreign_key(error, base::Error::InvalidInput.into()))
    }
}
