//! The `home_agent.work_notice` table: the end of a copy or task, waiting to
//! be told to the agent in its conversation.

use crate::entities::db::session::SessionId;
use sqlx::PgConnection;
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// A row of `home_agent.work_notice`. `text` is 1 to 4000 characters;
/// `delivered_at` is `None` while it waits.
#[derive(Debug, Clone)]
pub struct WorkNoticeEntity {
    /// The work's own ID.
    pub id: Uuid,
    pub session_id: SessionId,
    /// The sign-in session a turn answering it runs as; `None`: it waits
    /// for the member.
    pub sign_in: Option<Uuid>,
    pub text: String,
    /// UTC.
    pub created_at: PrimitiveDateTime,
    /// UTC.
    pub delivered_at: Option<PrimitiveDateTime>,
}

impl Entity for WorkNoticeEntity {}

/// Keep the end of work `id` for session `session`; whether it is new (the
/// same end told twice is kept once). An unknown session is a foreign key
/// violation.
#[derive(Debug, Clone)]
pub struct InsertWorkNotice {
    pub id: Uuid,
    pub session: SessionId,
    pub sign_in: Option<Uuid>,
    pub text: String,
}

impl Query for InsertWorkNotice {
    type Effect = Write<WorkNoticeEntity>;
}

impl Execute<PgSource> for InsertWorkNotice {
    type Output = bool;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:InsertWorkNotice", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let done = sqlx::query!(
            r#"INSERT INTO "home_agent"."work_notice" ("id", "session_id", "sign_in", "text")
               VALUES ($1, $2, $3, $4) ON CONFLICT ("id") DO NOTHING"#,
            self.id,
            self.session as SessionId,
            self.sign_in,
            self.text,
        )
        .execute(conn)
        .await?;
        Ok(done.rows_affected() == 1)
    }
}

/// Session `session`'s waiting notices, oldest first.
#[derive(Debug, Clone, Copy)]
pub struct ListWaitingNotices {
    pub session: SessionId,
}

impl Query for ListWaitingNotices {
    type Effect = Read<WorkNoticeEntity>;
}

impl Execute<PgSource> for ListWaitingNotices {
    type Output = Vec<WorkNoticeEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListWaitingNotices", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            WorkNoticeEntity,
            r#"SELECT "id", "session_id" AS "session_id: SessionId", "sign_in", "text",
                   "created_at", "delivered_at"
               FROM "home_agent"."work_notice"
               WHERE "session_id" = $1 AND "delivered_at" IS NULL
               ORDER BY "created_at", "id""#,
            self.session as SessionId,
        )
        .fetch_all(conn)
        .await
    }
}

/// Mark session `session`'s waiting notices delivered at `at`: the notices
/// taken, oldest first. Two takers never take one notice twice.
#[derive(Debug, Clone, Copy)]
pub struct TakeWaitingNotices {
    pub session: SessionId,
    /// UTC.
    pub at: PrimitiveDateTime,
}

impl Query for TakeWaitingNotices {
    type Effect = Write<WorkNoticeEntity>;
}

impl Execute<PgSource> for TakeWaitingNotices {
    type Output = Vec<WorkNoticeEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:TakeWaitingNotices", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let mut taken = sqlx::query_as!(
            WorkNoticeEntity,
            r#"UPDATE "home_agent"."work_notice" SET "delivered_at" = $2
               WHERE "session_id" = $1 AND "delivered_at" IS NULL
               RETURNING "id", "session_id" AS "session_id: SessionId", "sign_in", "text",
                   "created_at", "delivered_at""#,
            self.session as SessionId,
            self.at,
        )
        .fetch_all(conn)
        .await?;
        taken.sort_by_key(|notice| (notice.created_at, notice.id));
        Ok(taken)
    }
}
