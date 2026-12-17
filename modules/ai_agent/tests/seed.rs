//! `manage-tool ai-agent seed-role`: the "Spend control" role.

mod common;

use ai_agent::entities::db::spend_role::{SPEND_CONTROL_ROLE_NAME, SeedOutcome};
use ai_agent::services::seed::{RoleSeedService, SeedSpendControlRole};
use common::{pg, redis, sync_permissions};
use kanau::processor::Processor;
use membership::entities::db::role::{ListRoles, PermissionsOfRole};
use sqlx::PgPool;

#[sqlx::test(migrations = "../../migrations")]
async fn seeding_twice_creates_one_role(pool: PgPool) {
    sync_permissions(&pool, redis().await).await;
    let seed = RoleSeedService::new(pg(&pool));
    assert_eq!(
        seed.process(SeedSpendControlRole).await.unwrap(),
        SeedOutcome::Created
    );
    assert_eq!(
        seed.process(SeedSpendControlRole).await.unwrap(),
        SeedOutcome::AlreadyPresent
    );
    let db = pg(&pool);
    let roles: Vec<_> = db
        .process(ListRoles)
        .await
        .unwrap()
        .into_iter()
        .filter(|role| role.name == SPEND_CONTROL_ROLE_NAME)
        .collect();
    assert_eq!(roles.len(), 1);
    let held = db
        .process(PermissionsOfRole { role: roles[0].id })
        .await
        .unwrap();
    let held: Vec<_> = held.into_iter().map(|name| name.0).collect();
    assert_eq!(held, ["ai_agent.spend_control"]);
}
