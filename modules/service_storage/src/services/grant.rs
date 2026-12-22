//! `GrantService`: what lets another module's operation reach one file or
//! directory of a member, and the end of the work done there.
//!
//! An operation is handed a [`Grant`], which it redeems at once
//! ([`RedeemGrant`]) and keeps the resulting [`Location`] and label, never
//! the grant:
//!
//! - a token the module that keeps the files issued for its member
//!   ([`IssueGrant`]), good for [`GRANT_TTL`] and any number of
//!   redemptions;
//! - a file of a member's agent storage an agent's script handed the
//!   operation ([`AgentFile`]): the operation grants itself access along
//!   the call, as its parameter says, read or write.
//!
//! When work whose destination came from a write grant ends, the module
//! that did it calls [`ReportWorkEnded`] with the grant's label, and
//! [`WorkEnded`] tells the issuer.

use crate::entities::redis::grant::{GRANT, GrantBody};
use crate::error::Error;
use crate::events::work::WorkEnded;
use crate::scope::{HomeFiles, Scope, SessionFiles, is_scope_name};
use crate::services::transfer::Location;
use crate::utils::key::{ObjectKey, is_object_key};
use base::entities::redis::RedisDb;
use base::events::Publisher;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::marker::PhantomData;
use std::time::SystemTime;
use uuid::Uuid;
use wakuwaku::entity::ReadWrite;

pub use crate::entities::redis::grant::GRANT_TTL;

/// The longest label, in bytes.
pub const MAX_LABEL_BYTES: usize = 200;

/// The prefix of a grant token.
pub const GRANT_PREFIX: &str = "grt_";

/// The longest text worth looking up as a token, in bytes.
const MAX_TOKEN_LEN: usize = 64;

/// What a grant allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantAccess {
    /// Read the file, or everything under the directory.
    Read,
    /// Create files under the directory.
    Write,
}

/// Where an agent keeps a file it can hand to an operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentStore {
    /// [`SessionFiles`].
    Session,
    /// [`HomeFiles`].
    Home,
}

impl AgentStore {
    /// The scope it keeps its files in.
    pub const fn scope(self) -> &'static str {
        match self {
            Self::Session => SessionFiles::NAME,
            Self::Home => HomeFiles::NAME,
        }
    }
}

/// A file or directory of a member's agent storage, as the agent's file
/// system describes a VFD its script handed an operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentFile {
    pub member: Uuid,
    pub store: AgentStore,
    /// The file's object key, or the directory's key prefix: empty or
    /// ending in `/`.
    pub base: String,
    pub directory: bool,
    /// What the agent recognizes work there by, as a grant's label.
    pub label: String,
}

/// What an operation is handed to reach a file or directory of a member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grant {
    /// A token from [`IssueGrant`]; JSON: the token.
    Token(String),
    /// A file an agent's script handed the operation; JSON: `{"$vfd": …}`,
    /// which only the script runtime makes
    /// ([`ai_toolset::VFD_KEY`]).
    File(AgentFile),
}

impl<'de> Deserialize<'de> for Grant {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error as _;
        match Value::deserialize(deserializer)? {
            Value::String(token) => Ok(Self::Token(token)),
            Value::Object(mut object) if object.len() == 1 => {
                let file = object
                    .remove(ai_toolset::VFD_KEY)
                    .ok_or_else(|| D::Error::custom("not a VFD"))?;
                AgentFile::deserialize(file)
                    .map(Self::File)
                    .map_err(D::Error::custom)
            }
            _ => Err(D::Error::custom("a VFD or a grant token is needed")),
        }
    }
}

/// Where `file` is and its label; [`Error::GrantInvalid`] for a key or a
/// label it could not have been made with.
fn located(file: AgentFile) -> Result<Redeemed, Error> {
    let base_fits = if file.directory {
        is_directory_prefix(&file.base)
    } else {
        is_object_key(&file.base)
    };
    if !base_fits || file.label.len() > MAX_LABEL_BYTES {
        return Err(Error::GrantInvalid);
    }
    Ok(Redeemed {
        location: Location {
            member: MemberId(file.member),
            scope: file.store.scope().to_owned(),
            base: file.base,
            directory: file.directory,
        },
        label: file.label,
    })
}

/// Issue a grant on a file or directory of `member` in scope `S`; the
/// token. `InvalidInput` for a directory prefix that is neither empty nor
/// a key followed by `/`, or a label over [`MAX_LABEL_BYTES`].
pub struct IssueGrant<S: Scope> {
    member: MemberId,
    base: String,
    directory: bool,
    access: GrantAccess,
    label: String,
    scope: PhantomData<fn() -> S>,
}

impl<S: Scope> IssueGrant<S> {
    /// A grant on the object `key`.
    pub fn file(member: MemberId, key: &ObjectKey, access: GrantAccess, label: String) -> Self {
        Self {
            member,
            base: key.as_str().to_owned(),
            directory: false,
            access,
            label,
            scope: PhantomData,
        }
    }

    /// A grant on everything whose key starts with `prefix`, which is
    /// empty or ends in `/`.
    pub fn directory(member: MemberId, prefix: String, access: GrantAccess, label: String) -> Self {
        Self {
            member,
            base: prefix,
            directory: true,
            access,
            label,
            scope: PhantomData,
        }
    }
}

/// Whether `prefix` names a directory: empty, or an object key followed by
/// `/`.
fn is_directory_prefix(prefix: &str) -> bool {
    prefix.is_empty() || prefix.strip_suffix('/').is_some_and(is_object_key)
}

/// A fresh grant token: `grt_` and 32 random bytes in unpadded base64url.
fn generate_token() -> String {
    let mut bytes = [0_u8; 32];
    rand::fill(&mut bytes);
    let mut token = String::with_capacity(GRANT_PREFIX.len().saturating_add(43));
    token.push_str(GRANT_PREFIX);
    URL_SAFE_NO_PAD.encode_string(bytes, &mut token);
    token
}

/// The name a token's grant is kept under.
fn token_hash(token: &str) -> [u8; 32] {
    *blake3::hash(token.as_bytes()).as_bytes()
}

/// Redeem `grant` for `access`: where it points and its label.
/// [`Error::GrantInvalid`] for a token that is unknown, has expired or
/// allows the other access, or a file that could not have been handed.
pub struct RedeemGrant {
    pub grant: Grant,
    pub access: GrantAccess,
}

/// A redeemed grant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redeemed {
    pub location: Location,
    pub label: String,
}

/// Tell the issuer of a write grant labelled `label` that work there ended.
/// An empty label tells nobody.
pub struct ReportWorkEnded {
    pub member: MemberId,
    pub label: String,
    pub work_id: Uuid,
    /// The module that did the work.
    pub source: &'static str,
    pub succeeded: bool,
    /// Fixed sentences with IDs, tool names and counts only.
    pub text: String,
}

/// Issues and redeems grants, and publishes the end of work.
#[derive(Clone)]
pub struct GrantService {
    redis: RedisDb<ReadWrite>,
    publisher: Publisher,
}

impl GrantService {
    pub const fn new(redis: RedisDb<ReadWrite>, publisher: Publisher) -> Self {
        Self { redis, publisher }
    }
}

impl<S: Scope> Processor<IssueGrant<S>> for GrantService {
    type Output = String;
    type Error = Error;

    #[tracing::instrument(name = "Service:IssueGrant", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: IssueGrant<S>) -> Result<String, Error> {
        const { assert!(is_scope_name(S::NAME)) };
        if input.label.len() > MAX_LABEL_BYTES
            || (input.directory && !is_directory_prefix(&input.base))
        {
            return Err(base::Error::InvalidInput.into());
        }
        let token = generate_token();
        self.redis
            .process(GRANT.put(
                &token_hash(&token),
                GrantBody {
                    member: input.member.0.into_bytes(),
                    scope: S::NAME.to_owned(),
                    base: input.base,
                    directory: input.directory,
                    write: input.access == GrantAccess::Write,
                    label: input.label,
                },
            ))
            .await?;
        Ok(token)
    }
}

impl Processor<RedeemGrant> for GrantService {
    type Output = Redeemed;
    type Error = Error;

    #[tracing::instrument(name = "Service:RedeemGrant", skip_all, err, fields(identity = tracing::field::Empty))]
    async fn process(&self, input: RedeemGrant) -> Result<Redeemed, Error> {
        let token = match input.grant {
            Grant::Token(token) => token,
            Grant::File(file) => {
                let redeemed = located(file)?;
                telemetry::record_identity(rebac::Subject::Member(redeemed.location.member.0));
                return Ok(redeemed);
            }
        };
        if !token.starts_with(GRANT_PREFIX) || token.len() > MAX_TOKEN_LEN {
            return Err(Error::GrantInvalid);
        }
        let body = self
            .redis
            .process(GRANT.get(&token_hash(&token)))
            .await?
            .ok_or(Error::GrantInvalid)?;
        if body.write != (input.access == GrantAccess::Write) {
            return Err(Error::GrantInvalid);
        }
        let member = MemberId(Uuid::from_bytes(body.member));
        telemetry::record_identity(rebac::Subject::Member(member.0));
        Ok(Redeemed {
            location: Location {
                member,
                scope: body.scope,
                base: body.base,
                directory: body.directory,
            },
            label: body.label,
        })
    }
}

impl Processor<ReportWorkEnded> for GrantService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:ReportWorkEnded", skip_all, err, fields(identity = %rebac::Subject::Member(input.member.0)))]
    async fn process(&self, input: ReportWorkEnded) -> Result<(), Error> {
        if input.label.is_empty() {
            return Ok(());
        }
        let ended_at_unix_ms = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |since| {
                i64::try_from(since.as_millis()).unwrap_or(i64::MAX)
            });
        self.publisher
            .publish(WorkEnded {
                member_id: input.member.0,
                label: input.label,
                work_id: input.work_id,
                source: input.source.to_owned(),
                succeeded: input.succeeded,
                text: input.text,
                ended_at_unix_ms,
            })
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_directory_prefix_is_empty_or_a_key_and_a_slash() {
        for prefix in ["", "a/", "a/b/"] {
            assert!(is_directory_prefix(prefix), "{prefix:?}");
        }
        for prefix in ["a", "/", "a//", "../", "a b/"] {
            assert!(!is_directory_prefix(prefix), "{prefix:?}");
        }
    }

    #[test]
    fn tokens_have_their_prefix_and_differ() {
        let a = generate_token();
        let b = generate_token();
        assert!(a.starts_with(GRANT_PREFIX));
        assert_eq!(a.len(), GRANT_PREFIX.len().saturating_add(43));
        assert!(a.len() <= MAX_TOKEN_LEN);
        assert_ne!(a, b);
    }

    fn file(base: &str, directory: bool) -> AgentFile {
        AgentFile {
            member: Uuid::nil(),
            store: AgentStore::Session,
            base: base.to_owned(),
            directory,
            label: "home_agent:s:t".to_owned(),
        }
    }

    #[test]
    fn a_handed_file_is_located_in_its_store() {
        let redeemed = located(file("s/disc/", true)).unwrap();
        assert_eq!(redeemed.location.scope, SessionFiles::NAME);
        assert_eq!(redeemed.location.base, "s/disc/");
        assert_eq!(redeemed.label, "home_agent:s:t");
        for (base, directory) in [("s/disc", true), ("s/a/", false), ("../x", false)] {
            assert!(
                matches!(located(file(base, directory)), Err(Error::GrantInvalid)),
                "{base:?}"
            );
        }
    }

    #[test]
    fn a_grant_is_a_token_or_a_vfd_and_nothing_else() {
        let token: Grant = serde_json::from_value(serde_json::json!("grt_x")).unwrap();
        assert_eq!(token, Grant::Token("grt_x".to_owned()));
        let vfd = serde_json::json!({ "$vfd": {
            "member": Uuid::nil(), "store": "home", "base": "a.txt",
            "directory": false, "label": "",
        }});
        assert!(matches!(
            serde_json::from_value::<Grant>(vfd),
            Ok(Grant::File(AgentFile {
                store: AgentStore::Home,
                ..
            }))
        ));
        let forged = serde_json::json!({
            "member": Uuid::nil(), "store": "home", "base": "a.txt",
            "directory": false, "label": "",
        });
        assert!(serde_json::from_value::<Grant>(forged).is_err());
    }
}
