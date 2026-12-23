//! `home_agent.unattended_turn`: the assistant continued a conversation
//! after a copy or task ended, with nobody there, and asked to notify the
//! member (`UnattendedTurnEnded`).

use notification::services::channel::ChannelKey;
use notification::services::email::EmailKind;
use notification::services::inbox::{INBOX, InboxKind};
use notification::services::kind::{Category, Identity, NotificationKind};
use uuid::Uuid;

/// Tells a member their assistant took a turn while they were away, and
/// whether it finished. In the inbox by default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnattendedTurn {
    pub member_id: Uuid,
    pub turn_id: Uuid,
    /// The conversation's title; `Untitled` for one without.
    pub session_title: String,
    pub finished: bool,
}

impl UnattendedTurn {
    pub fn new(member_id: Uuid, turn_id: Uuid, session_title: &str, finished: bool) -> Self {
        let session_title = if session_title.trim().is_empty() {
            "Untitled".to_owned()
        } else {
            session_title.to_owned()
        };
        Self {
            member_id,
            turn_id,
            session_title,
            finished,
        }
    }
}

impl NotificationKind for UnattendedTurn {
    const KEY: &'static str = "home_agent.unattended_turn";
    const CATEGORY: Category = Category::Membership;
    const MANDATORY: bool = false;
    const DEFAULT_CHANNELS: &'static [ChannelKey] = &[INBOX];

    fn identity(&self, identity: &mut Identity) {
        // One notice per turn.
        identity.push_uuid(self.turn_id);
    }
}

notification::email_templates!(UnattendedTurn {
    En => ("unattended_turn/en/email_subject.txt", "unattended_turn/en/email.html"),
    Ja => ("unattended_turn/ja/email_subject.txt", "unattended_turn/ja/email.html"),
});

impl EmailKind for UnattendedTurn {}

notification::inbox_templates!(UnattendedTurn {
    En => ("unattended_turn/en/inbox_title.txt", "unattended_turn/en/inbox_body.txt"),
    Ja => ("unattended_turn/ja/inbox_title.txt", "unattended_turn/ja/inbox_body.txt"),
});

impl InboxKind for UnattendedTurn {}
