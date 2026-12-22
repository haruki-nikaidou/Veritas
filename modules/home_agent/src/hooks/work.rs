//! Tells a conversation's agent that a copy or task it started ended.

use crate::services::files::FilesService;
use crate::services::notice::{NoticeService, Queued, parse_label};
use crate::services::turn::{DeliverNotices, TurnService};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use service_storage::events::work::WorkEnded;
use std::num::NonZeroUsize;
use wakuwaku::iggy::EventHandler;
use wakuwaku::iggy::error::HandleError;

/// Consumer of `service_storage_work`'s [`WorkEnded`]: keeps the end of
/// work a turn of this module started as a notice of its conversation and
/// starts a turn telling it. Work that ended after its conversation was
/// deleted has what it stored deleted too. Other modules' labels are
/// skipped.
pub struct QueueWorkNotice {
    notices: NoticeService,
    turns: TurnService,
    files: FilesService,
}

impl QueueWorkNotice {
    pub const fn new(notices: NoticeService, turns: TurnService, files: FilesService) -> Self {
        Self {
            notices,
            turns,
            files,
        }
    }
}

impl EventHandler<WorkEnded> for QueueWorkNotice {
    const MAX_BATCH: NonZeroUsize = NonZeroUsize::MIN;

    #[tracing::instrument(name = "Hook:WorkEnded", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn handle(&self, run: &[WorkEnded]) -> Result<(), HandleError> {
        for event in run {
            telemetry::record_identity(rebac::Subject::Member(event.member_id));
            let Some((session, turn)) = parse_label(&event.label) else {
                continue;
            };
            let queued = self
                .notices
                .queue(event.work_id, session, turn, &event.text)
                .await
                .map_err(HandleError::from)?;
            if queued == Queued::SessionGone {
                self.files
                    .purge_session(MemberId(event.member_id), session)
                    .await
                    .map_err(HandleError::from)?;
                continue;
            }
            // A notice not delivered now goes with the next turn's end or
            // the member's next message.
            if let Err(error) = self.turns.process(DeliverNotices { session }).await {
                tracing::warn!(%error, "a notice waits");
            }
        }
        Ok(())
    }
}
