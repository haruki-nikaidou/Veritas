//! Whether something happened in a session nobody here started: what the
//! web app polls to follow turns Veritas started for ended work.

use super::SessionService;
use crate::entities::db::message::LastSeq;
use crate::entities::db::session::{FindSession, SessionId};
use crate::entities::db::work_notice::ListWaitingNotices;
use crate::entities::redis::turn::LIVE_TURN;
use crate::error::Error;
use crate::services::{UseGuard, member_of};
use kanau::processor::Processor;
use uuid::Uuid;

/// Where a session stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Activity {
    /// The turn running now.
    pub live_turn: Option<Uuid>,
    /// The `seq` of its last message; 0 without messages.
    pub last_seq: i64,
    /// Ends of work waiting for the member's next message.
    pub waiting_notices: u32,
}

/// Where the guard's member's session `id` stands.
pub struct GetActivity {
    pub guard: UseGuard,
    pub id: SessionId,
}

impl Processor<GetActivity> for SessionService {
    type Output = Activity;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetActivity", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetActivity) -> Result<Activity, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        let session = self
            .db
            .process(FindSession {
                id: input.id,
                member,
            })
            .await?
            .ok_or(base::Error::NotFound)?;
        let live_turn = self
            .redis
            .process(LIVE_TURN.get(session.id.0.as_bytes()))
            .await?
            .map(|live| live.turn_id);
        let last_seq = self
            .db
            .process(LastSeq {
                session: session.id,
            })
            .await?;
        let waiting = self
            .db
            .process(ListWaitingNotices {
                session: session.id,
            })
            .await?;
        Ok(Activity {
            live_turn,
            last_seq,
            waiting_notices: u32::try_from(waiting.len()).unwrap_or(u32::MAX),
        })
    }
}
