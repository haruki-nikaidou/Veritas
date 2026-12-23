//! Tells a member their assistant took a turn while they were away, when the
//! assistant asked for it.

use crate::events::turn::UnattendedTurnEnded;
use crate::services::notice_kind::UnattendedTurn;
use kanau::processor::Processor;
use notification::services::channel::ChannelSet;
use notification::services::deliver::{Deliver, NotificationService};
use rebac::Subject;
use std::num::NonZeroUsize;
use wakuwaku::ServiceCreation;
use wakuwaku::iggy::EventHandler;
use wakuwaku::iggy::error::HandleError;

/// Consumer of `home_agent_turn`'s [`UnattendedTurnEnded`].
pub struct NotifyUnattendedTurn<S> {
    notifier: NotificationService<S>,
}

impl<S: Clone> ServiceCreation for NotifyUnattendedTurn<S> {
    type Dep = NotificationService<S>;

    fn create_service(notifier: Self::Dep) -> Self {
        Self { notifier }
    }
}

impl<S: ChannelSet<UnattendedTurn>> EventHandler<UnattendedTurnEnded> for NotifyUnattendedTurn<S> {
    const MAX_BATCH: NonZeroUsize = NonZeroUsize::MIN;

    #[tracing::instrument(name = "Hook:UnattendedTurnEnded", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn handle(&self, run: &[UnattendedTurnEnded]) -> Result<(), HandleError> {
        for event in run {
            telemetry::record_identity(Subject::Member(event.member_id));
            self.notifier
                .process(Deliver {
                    kind: UnattendedTurn::new(
                        event.member_id,
                        event.turn_id,
                        &event.session_title,
                        event.finished,
                    ),
                    recipients: vec![Subject::Member(event.member_id)],
                })
                .await?;
        }
        Ok(())
    }
}
