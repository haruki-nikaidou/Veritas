//! What a turn gets while a task runner is connected: the `tasks` object
//! and the skills Veritas ships for it.

use super::TurnService;
use crate::entities::redis::skill_index::IndexedSkill;
use crate::error::Error;
use crate::services::builtin_skills::{BuiltinSkill, ENCODE_BLURAY};
use crate::services::hosts::tasks::TasksHost;
use ai_background_task::services::task::RunnerOnline;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;

impl TurnService {
    /// The `tasks` object and the shipped skills, while a runner is
    /// connected; nothing otherwise.
    pub(super) async fn runner_extras(
        &self,
        member: MemberId,
    ) -> Result<(Option<TasksHost>, Vec<&'static BuiltinSkill>), Error> {
        let online = match self.tasks.process(RunnerOnline).await {
            Ok(online) => online,
            Err(error) => {
                tracing::warn!(%error, "whether a task runner is connected is unknown");
                false
            }
        };
        if !online {
            return Ok((None, Vec::new()));
        }
        Ok((
            Some(TasksHost::new(self.tasks.clone(), member)),
            vec![&ENCODE_BLURAY],
        ))
    }
}

/// Add each of `builtin` the member has no skill of its name of to
/// `skills`, enabled.
pub(super) fn add_builtin(skills: &mut Vec<IndexedSkill>, builtin: &[&'static BuiltinSkill]) {
    for skill in builtin {
        if skills.iter().all(|own| own.name != skill.name) {
            skills.push(IndexedSkill {
                name: skill.name.to_owned(),
                description: skill.description.to_owned(),
                enabled: true,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_members_skill_of_the_same_name_wins() {
        let mut skills = vec![IndexedSkill {
            name: "encode-bluray".into(),
            description: "Mine.".into(),
            enabled: false,
        }];
        add_builtin(&mut skills, &[&ENCODE_BLURAY]);
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].description, "Mine.");

        let mut skills = Vec::new();
        add_builtin(&mut skills, &[&ENCODE_BLURAY]);
        assert_eq!(skills[0].name, "encode-bluray");
        assert!(skills[0].enabled);
    }
}
