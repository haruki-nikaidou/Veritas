//! The toolset `bugs`: who may report, and who may edit a report.

mod common;

use ai_agent::ai::Bugs;
use ai_agent::services::ManageRule;
use ai_agent::services::bug_report::{BugReportService, DeleteBugReport};
use ai_toolset::{Approver, OpCall, ToolError, ToolFuture, Toolset, toolset};
use common::{caller, member, pg, redis, sync_permissions};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::resolver::PermissionResolver;
use rebac::{Action, Caller, Organization};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;
use wakuwaku::entity::Db;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::proof::{CheckOrder, prove};

/// Approves every call.
struct Yes;

impl Approver for Yes {
    fn approve<'a>(&'a self, _: OpCall<'a>) -> ToolFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }
}

struct Env {
    pool: PgPool,
    bugs: Arc<dyn Toolset>,
    reports: BugReportService,
    resolver: PermissionResolver,
}

async fn env(pool: PgPool) -> Env {
    let redis = redis().await;
    sync_permissions(&pool, redis.clone()).await;
    let reports = BugReportService::new(pg(&pool));
    let resolver = PermissionResolver::new(Db::new(PgSource::new(pool.clone())), redis);
    Env {
        bugs: toolset(Bugs::new(reports.clone(), resolver.clone())),
        pool,
        reports,
        resolver,
    }
}

impl Env {
    /// A member holding `permissions`, through a role of its own.
    async fn holding(&self, username: &str, permissions: &[&str]) -> Caller {
        let member: MemberId = member(&self.pool, username).await;
        let role = Uuid::now_v7();
        sqlx::query(
            r#"INSERT INTO "membership"."role" ("id", "kind", "scope", "name")
               VALUES ($1, 'custom', 'organization', $2)"#,
        )
        .bind(role)
        .bind(username)
        .execute(&self.pool)
        .await
        .unwrap();
        for permission in permissions {
            sqlx::query(
                r#"INSERT INTO "membership"."role_permission"
                       ("role_id", "permission_name", "scope", "role_kind")
                   VALUES ($1, $2, 'organization', 'custom')"#,
            )
            .bind(role)
            .bind(permission)
            .execute(&self.pool)
            .await
            .unwrap();
        }
        sqlx::query(
            r#"INSERT INTO "membership"."organization_role_grant"
                   ("id", "role_id", "role_kind", "subject_id", "subject_kind")
               VALUES ($1, $2, 'custom', $3, 'member')"#,
        )
        .bind(Uuid::now_v7())
        .bind(role)
        .bind(member.0)
        .execute(&self.pool)
        .await
        .unwrap();
        caller(member)
    }

    async fn call(&self, caller: &Caller, op: &str, args: Value) -> Result<Value, ToolError> {
        self.bugs.call(caller, op, args, &Yes).await
    }

    async fn complain(&self, caller: &Caller, title: &str) -> Value {
        self.call(
            caller,
            "complain",
            json!({ "title": title, "body": "It *fails*." }),
        )
        .await
        .unwrap()
    }
}

fn not_found() -> ToolError {
    ToolError::from(base::Error::NotFound)
}

fn invalid() -> ToolError {
    ToolError::from(base::Error::InvalidInput)
}

#[sqlx::test(migrations = "../../migrations")]
async fn only_the_edit_key_edits_a_report_and_only_for_an_hour(pool: PgPool) {
    let env = env(pool).await;
    let ann = env.holding("ann", &["ai_agent.use"]).await;
    let filed = env.complain(&ann, "torrents.list fails").await;
    let other = env.complain(&ann, "books.accounts is empty").await;
    let key = &filed["edit_key"];

    // One part changes, the other stays; the other report is untouched.
    let edit = json!({ "edit_key": key, "title": "torrents.list times out" });
    env.call(&ann, "edit", edit.clone()).await.unwrap();
    let report = env
        .call(&ann, "get", json!({ "id": filed["id"] }))
        .await
        .unwrap();
    assert_eq!(report["title"], "torrents.list times out");
    assert_eq!(report["body"], "It *fails*.");
    let untouched = env
        .call(&ann, "get", json!({ "id": other["id"] }))
        .await
        .unwrap();
    assert_eq!(untouched["title"], "books.accounts is empty");

    // The report's ID, which every reader has, is no key.
    let by_id = json!({ "edit_key": filed["id"], "title": "Mine now" });
    assert_eq!(env.call(&ann, "edit", by_id).await, Err(not_found()));
    assert_eq!(
        env.call(&ann, "edit", json!({ "edit_key": key })).await,
        Err(invalid())
    );

    sqlx::query(
        r#"UPDATE "ai_agent"."bug_report" SET "created_at" = "created_at" - interval '1 hour'"#,
    )
    .execute(&env.pool)
    .await
    .unwrap();
    assert_eq!(env.call(&ann, "edit", edit).await, Err(not_found()));
}

#[sqlx::test(migrations = "../../migrations")]
async fn members_with_use_read_every_report_and_only_managers_delete(pool: PgPool) {
    let env = env(pool).await;
    let ann = env.holding("ann", &["ai_agent.use"]).await;
    let bob = env.holding("bob", &["ai_agent.use"]).await;
    let eve = env.holding("eve", &["ai_agent.spend_control"]).await;
    let max = env
        .holding("max", &["ai_agent.use", "ai_agent.manage"])
        .await;
    env.complain(&ann, "First").await;
    let second = env.complain(&ann, "Second").await;

    // Nobody but the filing agent is shown an edit key.
    let page = env.call(&bob, "list", json!({ "limit": 1 })).await.unwrap();
    assert_eq!(page["reports"][0]["title"], "Second");
    assert!(page["reports"][0].get("edit_key").is_none());
    let rest = env
        .call(&bob, "list", json!({ "after": page["next"] }))
        .await
        .unwrap();
    assert_eq!(rest["reports"].as_array().map(Vec::len), Some(1));
    assert_eq!(rest["reports"][0]["title"], "First");
    assert_eq!(rest["next"], Value::Null);

    assert_eq!(env.bugs.permitted(&eve).await, Ok(vec![]));
    for (op, args) in [
        ("complain", json!({ "title": "t", "body": "b" })),
        ("list", Value::Null),
        ("get", json!({ "id": second["id"] })),
    ] {
        assert_eq!(
            env.call(&eve, op, args).await,
            Err(ToolError::permission_denied()),
            "{op}"
        );
    }

    let may_manage = |caller: Caller| {
        prove::<_, ManageRule>(
            Action::new(caller, Organization),
            &env.resolver,
            CheckOrder::Sequential,
        )
    };
    assert!(may_manage(bob.clone()).await.is_err());
    let id = second["id"].as_str().unwrap().parse().unwrap();
    let guard = may_manage(max.clone()).await.unwrap();
    env.reports
        .process(DeleteBugReport { guard, id })
        .await
        .unwrap();
    assert_eq!(
        env.call(&bob, "get", json!({ "id": id.to_string() })).await,
        Err(not_found())
    );
    // Its key edits nothing any more.
    let edit = json!({ "edit_key": second["edit_key"], "title": "Back" });
    assert_eq!(env.call(&ann, "edit", edit).await, Err(not_found()));
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_report_out_of_bounds_is_refused(pool: PgPool) {
    let env = env(pool).await;
    let ann = env.holding("ann", &["ai_agent.use"]).await;
    let long = |chars: usize| "あ".repeat(chars);
    for (title, body) in [
        (" ".to_owned(), "b".to_owned()),
        ("t".to_owned(), "\n".to_owned()),
        (long(201), "b".to_owned()),
        ("t".to_owned(), long(16_001)),
        ("t".to_owned(), "\0".to_owned()),
    ] {
        assert_eq!(
            env.call(&ann, "complain", json!({ "title": title, "body": body }))
                .await,
            Err(invalid())
        );
    }
    let filed = env
        .call(
            &ann,
            "complain",
            json!({ "title": long(200), "body": long(16_000) }),
        )
        .await;
    assert!(filed.is_ok());
}
