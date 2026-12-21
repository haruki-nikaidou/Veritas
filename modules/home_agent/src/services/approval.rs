//! `ApprovalGate`: the approver of a turn. Every operation of the turn is
//! put to it once its rule is proven; one that destroys something runs only
//! with the member's approval of exactly that call.

use crate::entities::db::approval::{ConsumeApproval, RequestApproval};
use crate::entities::db::session::SessionId;
use crate::entities::redis::turn::{TURN_STREAM, TurnChunk};
use ai_toolset::{Approver, Effect, OpCall, ToolError, ToolFuture};
use base::entities::redis::RedisDb;
use kanau::processor::Processor;
use std::sync::{Arc, Mutex};
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// The gate of one turn.
pub struct ApprovalGate {
    db: Db<PgSource, ReadWrite>,
    redis: RedisDb<ReadWrite>,
    session: SessionId,
    /// The turn's name in [`TURN_STREAM`].
    stream_key: [u8; 32],
    /// Every operation the turn called, as `<toolset>.<op>`.
    ops: Arc<Mutex<Vec<String>>>,
}

impl ApprovalGate {
    pub const fn new(
        db: Db<PgSource, ReadWrite>,
        redis: RedisDb<ReadWrite>,
        session: SessionId,
        stream_key: [u8; 32],
        ops: Arc<Mutex<Vec<String>>>,
    ) -> Self {
        Self {
            db,
            redis,
            session,
            stream_key,
            ops,
        }
    }

    async fn check(&self, call: OpCall<'_>) -> Result<(), ToolError> {
        if let Ok(mut ops) = self.ops.lock() {
            ops.push(format!("{}.{}", call.toolset, call.op));
        }
        if call.effect != Effect::Destroy {
            return Ok(());
        }
        let used = self
            .db
            .process(ConsumeApproval {
                session: self.session,
                toolset: call.toolset.to_owned(),
                op: call.op.to_owned(),
                args: call.args.clone(),
            })
            .await
            .map_err(|error| {
                tracing::error!(%error, "an approval could not be checked");
                ToolError::new("the approval could not be checked")
            })?;
        if used {
            return Ok(());
        }
        self.request(call).await.map_err(|error| {
            tracing::error!(%error, "an approval could not be requested");
            ToolError::new("the approval could not be requested")
        })?;
        Err(ToolError::new(format!(
            "approval required: the member has been asked to approve {}.{} with these \
             arguments. Do not call it again in this reply: say what you are waiting for and stop.",
            call.toolset, call.op
        )))
    }

    /// Ask the member, and tell the turn's followers.
    async fn request(&self, call: OpCall<'_>) -> Result<(), crate::error::Error> {
        let approval_id = self
            .db
            .process(RequestApproval {
                id: Uuid::now_v7(),
                session: self.session,
                toolset: call.toolset.to_owned(),
                op: call.op.to_owned(),
                args: call.args.clone(),
            })
            .await?;
        self.redis
            .process(TURN_STREAM.append(
                &self.stream_key,
                TurnChunk::ApprovalRequested {
                    approval_id,
                    toolset: call.toolset.to_owned(),
                    op: call.op.to_owned(),
                    args_json: call.args.to_string(),
                },
            ))
            .await?;
        Ok(())
    }
}

impl Approver for ApprovalGate {
    fn approve<'a>(&'a self, call: OpCall<'a>) -> ToolFuture<'a, ()> {
        Box::pin(self.check(call))
    }
}
