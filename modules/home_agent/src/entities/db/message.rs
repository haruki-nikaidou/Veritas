//! The `home_agent.message` table: what a session's turns said, in order.

use crate::entities::db::session::SessionId;
use serde_json::Value;
use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::postgres::{PgArgumentBuffer, PgTypeInfo, PgValueRef};
use sqlx::{Decode, Encode, PgConnection, Postgres, Type};
use time::PrimitiveDateTime;
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Entity, Execute, Query, Read, Write};

/// What a message is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    /// The member's message, or Veritas's notice to the agent on the
    /// member's behalf.
    User,
    /// A model turn: text, reasoning and tool calls.
    Assistant,
    /// The results of the tool calls of the assistant message before it.
    Tool,
    /// What the member is told about a turn that ended without a reply;
    /// the model never reads it.
    Notice,
}

impl MessageKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
            Self::Tool => "tool",
            Self::Notice => "notice",
        }
    }
}

impl Type<Postgres> for MessageKind {
    fn type_info() -> PgTypeInfo {
        <&str as Type<Postgres>>::type_info()
    }

    fn compatible(ty: &PgTypeInfo) -> bool {
        <&str as Type<Postgres>>::compatible(ty)
    }
}

impl Encode<'_, Postgres> for MessageKind {
    fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        <&str as Encode<Postgres>>::encode(self.as_str(), buf)
    }
}

impl<'r> Decode<'r, Postgres> for MessageKind {
    fn decode(value: PgValueRef<'r>) -> Result<Self, BoxDynError> {
        match <&str as Decode<Postgres>>::decode(value)? {
            "user" => Ok(Self::User),
            "assistant" => Ok(Self::Assistant),
            "tool" => Ok(Self::Tool),
            "notice" => Ok(Self::Notice),
            other => Err(format!("unknown message kind {other:?}").into()),
        }
    }
}

/// A row of `home_agent.message`. `seq` is positive and unique within the
/// session; `content` is `None` exactly for a notice.
#[derive(Debug, Clone)]
pub struct MessageEntity {
    pub id: Uuid,
    pub session_id: SessionId,
    pub seq: i64,
    pub turn_id: Uuid,
    pub kind: MessageKind,
    /// The message as the model read or wrote it (rig's `Message`).
    pub content: Option<Value>,
    /// What the member is shown where `content` does not say it.
    pub display: Option<Value>,
    /// UTC.
    pub created_at: PrimitiveDateTime,
}

impl Entity for MessageEntity {}

/// A message [`AppendMessages`] writes.
#[derive(Debug, Clone)]
pub struct NewMessage {
    pub id: Uuid,
    pub kind: MessageKind,
    pub content: Option<Value>,
    pub display: Option<Value>,
}

/// Append `rows` to session `session` as written by turn `turn`, numbered
/// on from its last message. The first `seq` written; `None` for no rows.
#[derive(Debug, Clone)]
pub struct AppendMessages {
    pub session: SessionId,
    pub turn: Uuid,
    pub rows: Vec<NewMessage>,
}

impl Query for AppendMessages {
    type Effect = Write<MessageEntity>;
}

impl Execute<PgSource> for AppendMessages {
    type Output = Option<i64>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:AppendMessages", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        if self.rows.is_empty() {
            return Ok(None);
        }
        let mut ids = Vec::with_capacity(self.rows.len());
        let mut kinds = Vec::with_capacity(self.rows.len());
        let mut contents = Vec::with_capacity(self.rows.len());
        let mut displays = Vec::with_capacity(self.rows.len());
        for row in self.rows {
            ids.push(row.id);
            kinds.push(row.kind.as_str().to_owned());
            contents.push(row.content);
            displays.push(row.display);
        }
        let row = sqlx::query_file!(
            "sql/append_messages.sql",
            self.session as SessionId,
            self.turn,
            &ids,
            &kinds,
            &contents as &[Option<Value>],
            &displays as &[Option<Value>],
        )
        .fetch_one(conn)
        .await?;
        Ok(row.first)
    }
}

/// Session `session`'s messages after `after_seq`, in order.
#[derive(Debug, Clone, Copy)]
pub struct ListHistory {
    pub session: SessionId,
    pub after_seq: i64,
}

impl Query for ListHistory {
    type Effect = Read<MessageEntity>;
}

impl Execute<PgSource> for ListHistory {
    type Output = Vec<MessageEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListHistory", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            MessageEntity,
            r#"SELECT "id", "session_id" AS "session_id: SessionId", "seq", "turn_id",
                   "kind" AS "kind: MessageKind", "content", "display", "created_at"
               FROM "home_agent"."message"
               WHERE "session_id" = $1 AND "seq" > $2
               ORDER BY "seq""#,
            self.session as SessionId,
            self.after_seq,
        )
        .fetch_all(conn)
        .await
    }
}

/// The `seq` of session `session`'s last message; 0 without messages.
#[derive(Debug, Clone, Copy)]
pub struct LastSeq {
    pub session: SessionId,
}

impl Query for LastSeq {
    type Effect = Read<MessageEntity>;
}

impl Execute<PgSource> for LastSeq {
    type Output = i64;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:LastSeq", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        let row = sqlx::query!(
            r#"SELECT COALESCE(MAX("seq"), 0) AS "seq!" FROM "home_agent"."message"
               WHERE "session_id" = $1"#,
            self.session as SessionId,
        )
        .fetch_one(conn)
        .await?;
        Ok(row.seq)
    }
}

/// Session `session`'s `limit` messages before `before_seq`, newest first.
#[derive(Debug, Clone, Copy)]
pub struct ListPage {
    pub session: SessionId,
    pub before_seq: i64,
    pub limit: i64,
}

impl Query for ListPage {
    type Effect = Read<MessageEntity>;
}

impl Execute<PgSource> for ListPage {
    type Output = Vec<MessageEntity>;
    type Error = sqlx::Error;

    #[tracing::instrument(name = "SQL:ListPage", skip_all, err)]
    async fn execute(self, conn: &mut PgConnection) -> Result<Self::Output, Self::Error> {
        sqlx::query_as!(
            MessageEntity,
            r#"SELECT "id", "session_id" AS "session_id: SessionId", "seq", "turn_id",
                   "kind" AS "kind: MessageKind", "content", "display", "created_at"
               FROM "home_agent"."message"
               WHERE "session_id" = $1 AND "seq" < $2
               ORDER BY "seq" DESC
               LIMIT $3"#,
            self.session as SessionId,
            self.before_seq,
            self.limit,
        )
        .fetch_all(conn)
        .await
    }
}
