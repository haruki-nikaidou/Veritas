//! `skills`: the member's skills.

use super::{args, bare, method, no_such_method, thrown};
use crate::services::builtin_skills::BuiltinSkill;
use crate::services::skills::SkillService;
use crate::utils::skill_file::SkillFile;
use automation_script::{HostError, HostFuture, HostObject, MethodSpec};
use membership::entities::db::member::MemberId;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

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
                let mut listed: Vec<Value> = index
                    .iter()
                    .map(|skill| {
                        json!({
                            "name": skill.name,
                            "description": skill.description,
                            "enabled": skill.enabled,
                        })
                    })
                    .collect();
                for builtin in &self.builtin {
                    if index.iter().all(|skill| skill.name != builtin.name) {
                        listed.push(json!({
                            "name": builtin.name,
                            "description": builtin.description,
                            "enabled": true,
                            "builtin": true,
                        }));
                    }
                }
                Ok(Value::Array(listed))
            }
            "load" => {
                let NameArgs { name } = args(arguments)?;
                let own = self.skills.load(self.member, &name).await.map_err(thrown)?;
                if let Some((skill, files)) = own {
                    return Ok(json!({
                        "name": skill.name,
                        "description": skill.description,
                        "body": skill.body,
                        "files": files,
                    }));
                }
                let builtin = self
                    .builtin
                    .iter()
                    .find(|builtin| builtin.name == name)
                    .ok_or_else(|| HostError::new("no such skill"))?;
                Ok(json!({
                    "name": builtin.name,
                    "description": builtin.description,
                    "body": builtin.body,
                    "files": [],
                }))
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
                Ok(json!({ "name": saved.name }))
            }
            "remove" => {
                let NameArgs { name } = args(arguments)?;
                Ok(Value::Bool(
                    self.skills
                        .remove(self.member, &name)
                        .await
                        .map_err(thrown)?,
                ))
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
            bare("list", "Every skill: `[{name, description, enabled}]`."),
            method::<NameArgs>(
                "load",
                "Skill `name`: `{name, description, body, files}`, `files` being the paths in \
                 its directory. Throws `no such skill`.",
            ),
            method::<SaveArgs>(
                "save",
                "Store a skill as /skills/<name>/SKILL.md, enabled, replacing one of the same \
                 name. Answers `{name}`.",
            ),
            method::<NameArgs>(
                "remove",
                "Delete skill `name` with every file in its directory; whether it existed.",
            ),
        ]
    }

    fn call<'a>(&'a self, method: &'a str, args: Vec<Value>) -> HostFuture<'a> {
        Box::pin(self.call(method, args))
    }
}
