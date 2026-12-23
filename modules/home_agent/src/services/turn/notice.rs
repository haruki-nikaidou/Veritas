//! Turns Veritas starts itself: the end of work told to the agent while the
//! member may be away, and what follows such a turn.

use super::{Ending, Origin, TurnId, TurnService};
use crate::entities::db::session::{FindSessionById, SessionEntity, SessionId};
use crate::entities::redis::turn::TURN_LOCK;
use crate::error::Error;
use crate::events::turn::UnattendedTurnEnded;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use std::time::SystemTime;

/// Tell session `session`'s waiting notices to the agent in a turn of their
/// own, run as the sign-in of the turn that started the newest one: the
/// turn started, or `None` when nothing waits, a turn runs (it delivers
/// them when it ends), or that sign-in is no longer live or may no longer
/// use the agent (they wait for the member's next message).
pub struct DeliverNotices {
    pub session: SessionId,
}

impl Processor<DeliverNotices> for TurnService {
    type Output = Option<TurnId>;
    type Error = Error;

    #[tracing::instrument(name = "Service:DeliverNotices", skip_all, err, fields(identity = tracing::field::Empty, session = %input.session.0))]
    async fn process(&self, input: DeliverNotices) -> Result<Option<TurnId>, Error> {
        let waiting = self.notices.waiting(input.session).await?;
        let Some(newest) = waiting.last() else {
            return Ok(None);
        };
        let Some(session) = self
            .db
            .process(FindSessionById { id: input.session })
            .await?
        else {
            return Ok(None);
        };
        telemetry::record_identity(rebac::Subject::Member(session.member_id.0));
        let Some(lock) = self
            .redis
            .process(TURN_LOCK.try_lock(session.id.0.as_bytes()))
            .await?
        else {
            return Ok(None);
        };
        let member = session.member_id;
        let admitted = match newest.sign_in {
            Some(sign_in) => self.notices.admit(member, sign_in).await,
            None => Ok(None),
        };
        let guard = match admitted {
            Ok(Some(guard)) => guard,
            Ok(None) => {
                self.release(session.id, lock).await;
                return Ok(None);
            }
            Err(error) => {
                self.release(session.id, lock).await;
                return Err(error);
            }
        };
        let texts: Vec<String> = match self.notices.take(session.id).await {
            Ok(taken) => taken.into_iter().map(|notice| notice.text).collect(),
            Err(error) => {
                self.release(session.id, lock).await;
                return Err(error);
            }
        };
        if texts.is_empty() {
            // Another delivery took them.
            self.release(session.id, lock).await;
            return Ok(None);
        }
        let turn = self
            .start(
                guard,
                member,
                session,
                lock,
                Origin::Notice {
                    text: texts.join("\n"),
                },
            )
            .await?;
        Ok(Some(turn))
    }
}

/// Milliseconds since the Unix epoch.
fn unix_ms(at: SystemTime) -> i64 {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
        })
}

impl TurnService {
    /// After a turn released its session: tell the member about it when the
    /// agent asked to (`notify_user`, only ever set in a turn that ran
    /// without them), and tell the agent what waited meanwhile. Failures are
    /// logged; a notice that was not delivered waits.
    pub(super) async fn after_turn(
        &self,
        member: MemberId,
        session: &SessionEntity,
        turn: TurnId,
        ending: &Ending,
        notify_user: bool,
    ) {
        if notify_user {
            let published = self
                .publisher
                .publish(UnattendedTurnEnded {
                    member_id: member.0,
                    session_id: session.id.0,
                    turn_id: turn.0,
                    session_title: session.title.clone(),
                    finished: matches!(ending, Ending::Finished { .. }),
                    ended_at_unix_ms: unix_ms(SystemTime::now()),
                })
                .await;
            if let Err(error) = published {
                tracing::warn!(%error, turn = %turn.0, "the member is not told of a turn without them");
            }
        }
        if let Err(error) = self
            .process(DeliverNotices {
                session: session.id,
            })
            .await
        {
            tracing::warn!(%error, "waiting notices were not delivered");
        }
    }
}
