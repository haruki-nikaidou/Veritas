//! `NoticeService`: the end of a copy or task, kept for the conversation
//! whose turn started it, and the member's sign-in a turn answering it
//! runs as.
//!
//! A notice is told to the agent in a turn of its own while the sign-in of
//! the turn that started the work is still live and may use the agent;
//! otherwise it waits and goes with the member's next message.

use crate::entities::db::session::SessionId;
use crate::entities::db::turn::FindTurnSignIn;
use crate::entities::db::work_notice::{
    InsertWorkNotice, ListWaitingNotices, TakeWaitingNotices, WorkNoticeEntity,
};
use crate::error::Error;
use crate::services::{UseGuard, UseRule, now_utc};
use auth::services::authenticate::{AuthenticateError, AuthenticateSession, Authenticator};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use membership::services::resolver::PermissionResolver;
use rebac::{Organization, Subject};
use uuid::Uuid;
use wakuwaku::entity::sqlx::backend::PgSource;
use wakuwaku::entity::{Db, ReadWrite};

/// The prefix of the labels this module puts on its grants.
const LABEL_PREFIX: &str = "home_agent:";

/// The longest notice kept, in characters.
const MAX_NOTICE_CHARS: usize = 4000;

/// The session and turn a grant label `home_agent:<session>:<turn>` names;
/// `None` for any other label.
pub fn parse_label(label: &str) -> Option<(SessionId, Uuid)> {
    let (session, turn) = label.strip_prefix(LABEL_PREFIX)?.split_once(':')?;
    Some((
        SessionId(Uuid::parse_str(session).ok()?),
        Uuid::parse_str(turn).ok()?,
    ))
}

/// What [`NoticeService::queue`] did with a notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Queued {
    Added,
    /// The same end was told before.
    Known,
    /// The session was deleted.
    SessionGone,
}

/// Keeps notices and decides who a turn answering them runs as.
#[derive(Clone)]
pub struct NoticeService {
    db: Db<PgSource, ReadWrite>,
    authenticator: Authenticator,
    resolver: PermissionResolver,
}

impl NoticeService {
    pub const fn new(
        db: Db<PgSource, ReadWrite>,
        authenticator: Authenticator,
        resolver: PermissionResolver,
    ) -> Self {
        Self {
            db,
            authenticator,
            resolver,
        }
    }

    /// Keep `text`, the end of work `work_id` that turn `turn` of `session`
    /// started, with that turn's sign-in.
    #[tracing::instrument(name = "Service:NoticeService.queue", skip_all, err, fields(work = %work_id, session = %session.0, turn = %turn))]
    pub async fn queue(
        &self,
        work_id: Uuid,
        session: SessionId,
        turn: Uuid,
        text: &str,
    ) -> Result<Queued, Error> {
        let sign_in = self
            .db
            .process(FindTurnSignIn { id: turn, session })
            .await?
            .flatten();
        let text: String = text.chars().take(MAX_NOTICE_CHARS).collect();
        if text.trim().is_empty() {
            return Err(base::Error::InvalidInput.into());
        }
        let inserted = self
            .db
            .process(InsertWorkNotice {
                id: work_id,
                session,
                sign_in,
                text,
            })
            .await;
        match inserted {
            Ok(true) => Ok(Queued::Added),
            Ok(false) => Ok(Queued::Known),
            Err(sqlx::Error::Database(db)) if db.is_foreign_key_violation() => {
                Ok(Queued::SessionGone)
            }
            Err(error) => Err(error.into()),
        }
    }

    /// `session`'s waiting notices, oldest first.
    pub async fn waiting(&self, session: SessionId) -> Result<Vec<WorkNoticeEntity>, Error> {
        Ok(self.db.process(ListWaitingNotices { session }).await?)
    }

    /// Take `session`'s waiting notices to tell them now, oldest first.
    pub async fn take(&self, session: SessionId) -> Result<Vec<WorkNoticeEntity>, Error> {
        Ok(self
            .db
            .process(TakeWaitingNotices {
                session,
                at: now_utc(),
            })
            .await?)
    }

    /// The guard of `member` signed in as `sign_in`, while that sign-in is
    /// live and may use the agent; `None` otherwise.
    #[tracing::instrument(name = "Service:NoticeService.admit", skip_all, err, fields(identity = %rebac::Subject::Member(member.0)))]
    pub async fn admit(&self, member: MemberId, sign_in: Uuid) -> Result<Option<UseGuard>, Error> {
        let caller = match self
            .authenticator
            .process(AuthenticateSession { session: sign_in })
            .await
        {
            Ok(caller) => caller,
            Err(AuthenticateError::Rejected(_)) => return Ok(None),
            Err(AuthenticateError::Internal(error)) => return Err(error.into()),
        };
        if caller.subject() != Subject::Member(member.0) {
            return Ok(None);
        }
        match base::rpc::guard::<_, UseRule>(&self.resolver, caller, Organization).await {
            Ok(guard) => Ok(Some(guard)),
            Err(base::Error::PermissionsDenied | base::Error::StepUpRequired) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_modules_labels_name_a_turn() {
        let (session, turn) = (Uuid::now_v7(), Uuid::now_v7());
        assert_eq!(
            parse_label(&format!("home_agent:{session}:{turn}")),
            Some((SessionId(session), turn))
        );
        for label in [
            String::new(),
            format!("stream:{session}:{turn}"),
            format!("home_agent:{session}"),
            format!("home_agent:{session}:x"),
            format!("home_agent:{session}:{turn}:extra"),
        ] {
            assert_eq!(parse_label(&label), None, "{label:?}");
        }
    }
}
