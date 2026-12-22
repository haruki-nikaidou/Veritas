//! `SkillService`: the member's skills, each the directory
//! `/skills/<name>/` holding `SKILL.md` and its supporting files.

use crate::entities::redis::skill_index::{IndexedSkill, SKILL_INDEX, SkillIndex};
use crate::error::Error;
use crate::services::files::FilesService;
use crate::services::{UseGuard, member_of};
use crate::utils::skill_file::{SkillFile, parse, render};
use agent_fs::{FsError, Vfs};
use base::entities::redis::RedisDb;
use bytes::Bytes;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use wakuwaku::entity::ReadWrite;

/// The most skills an index lists.
const MAX_SKILLS: usize = 100;
const MAX_NAME_CHARS: usize = 64;
const MAX_DESCRIPTION_CHARS: usize = 512;
const MAX_BODY_CHARS: usize = 32_000;

/// Whether `name` is lowercase words of `a-z` and `0-9` joined by `-`, at
/// most 64 characters.
pub fn is_skill_name(name: &str) -> bool {
    name.len() <= MAX_NAME_CHARS
        && name.split('-').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

/// `InvalidInput` unless `skill` is within the limits.
fn check(skill: &SkillFile) -> Result<(), Error> {
    let description = skill.description.trim().chars().count();
    let body = skill.body.trim().chars().count();
    if is_skill_name(&skill.name)
        && (1..=MAX_DESCRIPTION_CHARS).contains(&description)
        && (1..=MAX_BODY_CHARS).contains(&body)
    {
        Ok(())
    } else {
        Err(base::Error::InvalidInput.into())
    }
}

/// The path of skill `name`'s `SKILL.md`.
fn skill_path(name: &str) -> String {
    format!("/skills/{name}/SKILL.md")
}

/// Reads and writes skills.
#[derive(Clone)]
pub struct SkillService {
    files: FilesService,
    redis: RedisDb<ReadWrite>,
}

impl SkillService {
    pub const fn new(files: FilesService, redis: RedisDb<ReadWrite>) -> Self {
        Self { files, redis }
    }

    /// `member`'s skills, at most 100 by name: every `<name>/SKILL.md`
    /// that parses and names its own directory.
    #[tracing::instrument(name = "Service:SkillService.index", skip_all, err, fields(identity = %rebac::Subject::Member(member.0)))]
    pub async fn index(&self, member: MemberId) -> Result<Vec<IndexedSkill>, Error> {
        let key = member.0.as_bytes();
        if let Some(index) = self.redis.process(SKILL_INDEX.get(key)).await? {
            return Ok(index.skills);
        }
        let vfs = self.files.vfs(member, None);
        let mut skills = Vec::new();
        for entry in vfs.list("/skills").await? {
            let Some(name) = entry
                .path
                .strip_prefix("/skills/")
                .and_then(|rest| rest.strip_suffix("/SKILL.md"))
                .filter(|name| is_skill_name(name))
            else {
                continue;
            };
            let Some(skill) = read_skill(&vfs, name).await? else {
                continue;
            };
            skills.push(IndexedSkill {
                name: skill.name,
                description: skill.description,
                enabled: skill.enabled,
            });
            if skills.len() == MAX_SKILLS {
                break;
            }
        }
        self.redis
            .process(SKILL_INDEX.put(
                key,
                SkillIndex {
                    skills: skills.clone(),
                },
            ))
            .await?;
        Ok(skills)
    }

    /// `member`'s skill `name` and the paths of the files in its directory.
    #[tracing::instrument(name = "Service:SkillService.load", skip_all, err, fields(identity = %rebac::Subject::Member(member.0)))]
    pub async fn load(
        &self,
        member: MemberId,
        name: &str,
    ) -> Result<Option<(SkillFile, Vec<String>)>, Error> {
        if !is_skill_name(name) {
            return Ok(None);
        }
        let vfs = self.files.vfs(member, None);
        let Some(skill) = read_skill(&vfs, name).await? else {
            return Ok(None);
        };
        let files = vfs
            .list(&format!("/skills/{name}"))
            .await?
            .into_iter()
            .map(|entry| entry.path)
            .collect();
        Ok(Some((skill, files)))
    }

    /// Store `skill` as `member`'s, replacing one of its name: the skill as
    /// stored. `InvalidInput` outside the limits.
    #[tracing::instrument(name = "Service:SkillService.save", skip_all, fields(identity = %rebac::Subject::Member(member.0)))]
    pub async fn save(&self, member: MemberId, skill: SkillFile) -> Result<SkillFile, Error> {
        check(&skill)?;
        let skill = SkillFile {
            description: skill.description.trim().to_owned(),
            ..skill
        };
        self.files
            .vfs(member, None)
            .write(&skill_path(&skill.name), Bytes::from(render(&skill)))
            .await?;
        Ok(skill)
    }

    /// Delete `member`'s skill `name` with every file in its directory;
    /// whether it had any.
    #[tracing::instrument(name = "Service:SkillService.remove", skip_all, err, fields(identity = %rebac::Subject::Member(member.0)))]
    pub async fn remove(&self, member: MemberId, name: &str) -> Result<bool, Error> {
        if !is_skill_name(name) {
            return Ok(false);
        }
        let vfs = self.files.vfs(member, None);
        let mut removed = false;
        for entry in vfs.list(&format!("/skills/{name}")).await? {
            removed |= vfs.remove(&entry.path).await?;
        }
        Ok(removed)
    }
}

/// Skill `name` of `vfs`, when its `SKILL.md` parses and names it.
async fn read_skill(vfs: &Vfs, name: &str) -> Result<Option<SkillFile>, Error> {
    let body = match vfs.read(&skill_path(name)).await {
        Ok(body) => body,
        Err(FsError::NotFound) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    Ok(std::str::from_utf8(&body)
        .ok()
        .and_then(parse)
        .filter(|skill| skill.name == name))
}

/// The guard's member's skills.
pub struct ListSkills {
    pub guard: UseGuard,
}

impl Processor<ListSkills> for SkillService {
    type Output = Vec<IndexedSkill>;
    type Error = Error;

    #[tracing::instrument(name = "Service:ListSkills", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: ListSkills) -> Result<Vec<IndexedSkill>, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        self.index(member).await
    }
}

/// The guard's member's skill `name`; `NotFound` without one.
pub struct GetSkill {
    pub guard: UseGuard,
    pub name: String,
}

impl Processor<GetSkill> for SkillService {
    type Output = SkillFile;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetSkill", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetSkill) -> Result<SkillFile, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        let (skill, _) = self
            .load(member, &input.name)
            .await?
            .ok_or(base::Error::NotFound)?;
        Ok(skill)
    }
}

/// Store the guard's member's skill. With `create`, [`Error::NameTaken`]
/// when it exists; without, `NotFound` when it does not. `InvalidInput`
/// outside the limits.
pub struct SaveSkill {
    pub guard: UseGuard,
    pub skill: SkillFile,
    pub create: bool,
}

impl Processor<SaveSkill> for SkillService {
    type Output = SkillFile;
    type Error = Error;

    #[tracing::instrument(name = "Service:SaveSkill", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SaveSkill) -> Result<SkillFile, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        check(&input.skill)?;
        let exists = self
            .files
            .vfs(member, None)
            .stat(&skill_path(&input.skill.name))
            .await?
            .is_some();
        match (input.create, exists) {
            (true, true) => return Err(Error::NameTaken),
            (false, false) => return Err(base::Error::NotFound.into()),
            _ => {}
        }
        self.save(member, input.skill).await
    }
}

/// Delete the guard's member's skill `name`; whether it existed.
pub struct DeleteSkill {
    pub guard: UseGuard,
    pub name: String,
}

impl Processor<DeleteSkill> for SkillService {
    type Output = bool;
    type Error = Error;

    #[tracing::instrument(name = "Service:DeleteSkill", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: DeleteSkill) -> Result<bool, Error> {
        let member = member_of(&input.guard.subject().caller)?;
        self.remove(member, &input.name).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_names_are_lowercase_words_joined_by_hyphens() {
        for name in ["weekly-report", "a", "x1-y2", &"a".repeat(64)] {
            assert!(is_skill_name(name), "{name:?}");
        }
        for name in ["", "-a", "a-", "a--b", "A", "a_b", "../x", &"a".repeat(65)] {
            assert!(!is_skill_name(name), "{name:?}");
        }
    }
}
