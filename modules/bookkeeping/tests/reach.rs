//! Whose books a caller reaches, by the permissions they hold.

mod common;

use bookkeeping::services::{Reach, reach, widest_reach};
use common::{caller, grant, member, read_only, redis, sync_permissions};
use membership::services::resolver::PermissionResolver;
use sqlx::PgPool;

#[sqlx::test(migrations = "../../migrations")]
async fn reach_follows_the_permissions(pool: PgPool) {
    let redis = redis().await;
    sync_permissions(&pool, redis.clone()).await;
    let resolver = PermissionResolver::new(read_only(&pool), redis);
    let nobody = member(&pool, "nobody").await;
    let user = member(&pool, "user").await;
    let controller = member(&pool, "controller").await;
    grant(&pool, user, &["bookkeeping.base"]).await;
    grant(
        &pool,
        controller,
        &["bookkeeping.base", "bookkeeping.spend_control"],
    )
    .await;

    assert!(matches!(
        reach(&resolver, caller(nobody), false).await,
        Err(base::Error::PermissionsDenied)
    ));
    assert!(matches!(
        widest_reach(&resolver, caller(nobody)).await,
        Err(base::Error::PermissionsDenied)
    ));

    let own = widest_reach(&resolver, caller(user)).await.unwrap();
    assert!(matches!(own, Reach::Own(_)));
    assert!(own.covers(user) && !own.covers(controller));
    assert_eq!(own.viewer(), Some(user));
    assert!(matches!(
        reach(&resolver, caller(user), true).await,
        Err(base::Error::PermissionsDenied)
    ));

    let all = widest_reach(&resolver, caller(controller)).await.unwrap();
    assert!(matches!(all, Reach::All(_)));
    assert!(all.covers(user));
    assert_eq!(all.viewer(), None);
    let own_listing = reach(&resolver, caller(controller), false).await.unwrap();
    assert!(matches!(own_listing, Reach::Own(_)));
}
