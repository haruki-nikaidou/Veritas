//! `skills`: the member's skills.

use super::{answer, args, bare, method, no_such_method, thrown};
use crate::services::builtin_skills::BuiltinSkill;
use crate::services::skills::SkillService;
use crate::utils::skill_file::SkillFile;
use automation_script::{HostError, HostFuture, HostObject, MethodSpec};
use membership::entities::db::member::MemberId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Deserialize, JsonSchema)]
struct NameArgs {
    /// The skill's name, lowercase words joined by `-`.
    name: String,
}

#[derive(Deserialize, JsonSchema)]
struct SaveArgs {
    /// Lowercase words joined by `-`, at most 64 characters.
    name: String,
    /// When to use it, one line of at most 512 characters: "Use when …".
    description: String,
    /// The instructions, Markdown, at most 32 000 characters.
    body: String,
}

#[derive(Serialize, JsonSchema)]
struct ListedSkill {
    name: String,
    description: String,
    enabled: bool,
    /// Whether it comes with Veritas.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    builtin: bool,
}

#[derive(Serialize, JsonSchema)]
struct Skill {
    name: String,
    description: String,
    /// The instructions, Markdown.
    body: String,
    /// The paths of the files in its directory.
    files: Vec<String>,
}

#[derive(Serialize, JsonSchema)]
struct SavedSkill {
    name: String,
}

/// The `skills` global of one member, with the skills Veritas ships that
/// this turn may use.
pub struct SkillsHost {
    skills: SkillService,
    member: MemberId,
    builtin: Vec<&'static BuiltinSkill>,
}

impl SkillsHost {
    pub const fn new(
        skills: SkillService,
        member: MemberId,
        builtin: Vec<&'static BuiltinSkill>,
    ) -> Self {
        Self {
            skills,
            member,
            builtin,
        }
    }

    async fn call(&self, method: &str, arguments: Vec<Value>) -> Result<Value, HostError> {
        match method {
            "list" => {
                let index = self.skills.index(self.member).await.map_err(thrown)?;
                let builtin: Vec<ListedSkill> = self
                    .builtin
                    .iter()
                    .filter(|builtin| index.iter().all(|skill| skill.name != builtin.name))
                    .map(|builtin| ListedSkill {
                        name: builtin.name.to_owned(),
                        description: builtin.description.to_owned(),
                        enabled: true,
                        builtin: true,
                    })
                    .collect();
                let own = index.into_iter().map(|skill| ListedSkill {
                    name: skill.name,
                    description: skill.description,
                    enabled: skill.enabled,
                    builtin: false,
                });
                answer(own.chain(builtin).collect::<Vec<_>>())
            }
            "load" => {
                let NameArgs { name } = args(arguments)?;
                let own = self.skills.load(self.member, &name).await.map_err(thrown)?;
                if let Some((skill, files)) = own {
                    return answer(Skill {
                        name: skill.name,
                        description: skill.description,
                        body: skill.body,
                        files,
                    });
                }
                let builtin = self
                    .builtin
                    .iter()
                    .find(|builtin| builtin.name == name)
                    .ok_or_else(|| HostError::new("no such skill"))?;
                answer(Skill {
                    name: builtin.name.to_owned(),
                    description: builtin.description.to_owned(),
                    body: builtin.body.to_owned(),
                    files: Vec::new(),
                })
            }
            "save" => {
                let SaveArgs {
                    name,
                    description,
                    body,
                } = args(arguments)?;
                let saved = self
                    .skills
                    .save(
                        self.member,
                        SkillFile {
                            name,
                            description,
                            enabled: true,
                            body,
                        },
                    )
                    .await
                    .map_err(|error| match error {
                        crate::error::Error::Internal(base::Error::InvalidInput) => HostError::new(
                            "invalid skill: the name is lowercase words joined by -, at most 64 \
                             characters; the description 1 to 512 characters; the body 1 to \
                             32 000",
                        ),
                        other => thrown(other),
                    })?;
                answer(SavedSkill { name: saved.name })
            }
            "remove" => {
                let NameArgs { name } = args(arguments)?;
                answer(
                    self.skills
                        .remove(self.member, &name)
                        .await
                        .map_err(thrown)?,
                )
            }
            other => Err(no_such_method(other)),
        }
    }
}

impl HostObject for SkillsHost {
    fn name(&self) -> &'static str {
        "skills"
    }

    fn description(&self) -> &'static str {
        "The member's skills: instructions for one kind of work, loaded when a task calls for them."
    }

    fn methods(&self) -> Vec<MethodSpec> {
        vec![
            bare::<Vec<ListedSkill>>("list", "Every skill."),
            method::<NameArgs, Skill>("load", "Skill `name`. Throws `no such skill`."),
            method::<SaveArgs, SavedSkill>(
                "save",
                "Store a skill as /skills/<name>/SKILL.md, enabled, replacing one of the same \
                 name.",
            ),
            method::<NameArgs, bool>(
                "remove",
                "Delete skill `name` with every file in its directory; whether it existed.",
            ),
        ]
    }

    fn call<'a>(&'a self, method: &'a str, args: Vec<Value>) -> HostFuture<'a> {
        Box::pin(self.call(method, args))
    }
}
