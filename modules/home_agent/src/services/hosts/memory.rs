//! `memory`: short records about the member, and Hindsight's long-term
//! memory when it is configured.

use super::{args, method, no_such_method, thrown};
use crate::entities::db::memory::{MemoryEntity, MemoryKind};
use crate::services::memory::MemoryBank;
use ai_agent::services::memory::{MemoryService, Recall};
use automation_script::{HostError, HostFuture, HostObject, MethodSpec};
use kanau::processor::Processor;
use membership::entities::db::member::MemberId;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

/// How much of a record's content a listing shows.
const LISTED_CONTENT_CHARS: usize = 120;

/// What a record is about.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Kind {
    /// Who the member and the people around them are.
    Profile,
    /// How the member likes things done.
    Preference,
    /// How the homelab and the household are set up.
    Fact,
    /// Anything else.
    Note,
}

impl From<Kind> for MemoryKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Profile => Self::Profile,
            Kind::Preference => Self::Preference,
            Kind::Fact => Self::Fact,
            Kind::Note => Self::Note,
        }
    }
}

#[derive(Deserialize, JsonSchema)]
struct SaveArgs {
    kind: Kind,
    /// A short name for the record, 1 to 120 characters; saving a key again
    /// replaces it.
    key: String,
    /// The fact, 1 to 2000 characters.
    content: String,
    /// Show it in every conversation. Default false.
    #[serde(default)]
    pinned: bool,
}

#[derive(Deserialize, JsonSchema)]
struct KeyArgs {
    kind: Kind,
    key: String,
}

#[derive(Deserialize, JsonSchema)]
struct SearchArgs {
    query: String,
    kind: Option<Kind>,
    /// 1 to 20; default 8.
    limit: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
struct ListArgs {
    kind: Option<Kind>,
}

#[derive(Deserialize, JsonSchema)]
struct RecallArgs {
    query: String,
}

/// `row` as a script sees it, its content cut to `chars` when set.
fn record(row: MemoryEntity, chars: Option<usize>) -> Value {
    let content = match chars {
        Some(chars) => row.content.chars().take(chars).collect(),
        None => row.content,
    };
    json!({
        "kind": row.kind.as_str(),
        "key": row.key,
        "content": content,
        "pinned": row.pinned,
        "updated_at": base::ai::rfc3339(row.updated_at),
    })
}

/// The `memory` global of one member.
pub struct MemoryHost {
    bank: MemoryBank,
    member: MemberId,
    /// Hindsight, when a memory backend is configured.
    hindsight: Option<MemoryService>,
}

impl MemoryHost {
    pub const fn new(bank: MemoryBank, member: MemberId, hindsight: Option<MemoryService>) -> Self {
        Self {
            bank,
            member,
            hindsight,
        }
    }

    async fn call(&self, method: &str, arguments: Vec<Value>) -> Result<Value, HostError> {
        match method {
            "save" => {
                let SaveArgs {
                    kind,
                    key,
                    content,
                    pinned,
                } = args(arguments)?;
                let row = self
                    .bank
                    .save(self.member, kind.into(), &key, &content, pinned)
                    .await
                    .map_err(|error| match error {
                        crate::error::Error::Internal(base::Error::InvalidInput) => HostError::new(
                            "invalid record: the key is 1 to 120 characters, the content 1 to \
                             2000, and a member keeps at most 2000 records",
                        ),
                        other => thrown(other),
                    })?;
                Ok(record(row, None))
            }
            "get" => {
                let KeyArgs { kind, key } = args(arguments)?;
                let row = self
                    .bank
                    .get(self.member, kind.into(), &key)
                    .await
                    .map_err(thrown)?;
                Ok(row.map_or(Value::Null, |row| record(row, None)))
            }
            "search" => {
                let SearchArgs { query, kind, limit } = args(arguments)?;
                let rows = self
                    .bank
                    .search(
                        self.member,
                        &query,
                        kind.map(Into::into),
                        limit.unwrap_or(8),
                    )
                    .await
                    .map_err(thrown)?;
                Ok(Value::Array(
                    rows.into_iter().map(|row| record(row, None)).collect(),
                ))
            }
            "list" => {
                let ListArgs { kind } = args(arguments)?;
                let rows = self
                    .bank
                    .list(self.member, kind.map(Into::into))
                    .await
                    .map_err(thrown)?;
                Ok(Value::Array(
                    rows.into_iter()
                        .map(|row| record(row, Some(LISTED_CONTENT_CHARS)))
                        .collect(),
                ))
            }
            "remove" => {
                let KeyArgs { kind, key } = args(arguments)?;
                Ok(Value::Bool(
                    self.bank
                        .remove(self.member, kind.into(), &key)
                        .await
                        .map_err(thrown)?,
                ))
            }
            "recall" => {
                let Some(hindsight) = &self.hindsight else {
                    return Err(no_such_method(method));
                };
                let RecallArgs { query } = args(arguments)?;
                let memories = hindsight
                    .process(Recall {
                        member: self.member,
                        query,
                    })
                    .await
                    .map_err(thrown)?;
                Ok(json!(memories))
            }
            other => Err(no_such_method(other)),
        }
    }
}

impl HostObject for MemoryHost {
    fn name(&self) -> &'static str {
        "memory"
    }

    fn description(&self) -> &'static str {
        "Short records about this member and household, kept across conversations."
    }

    fn methods(&self) -> Vec<MethodSpec> {
        let mut methods = vec![
            method::<SaveArgs>(
                "save",
                "Keep a record, replacing the one of the same kind and key. Answers the record.",
            ),
            method::<KeyArgs>("get", "The record of `kind` and `key`, or null."),
            method::<SearchArgs>(
                "search",
                "The records that bear on `query`, the closest first: \
                 `[{kind, key, content, pinned, updated_at}]`.",
            ),
            method::<ListArgs>(
                "list",
                "Every record, or those of `kind`, newest first, each content cut to 120 \
                 characters.",
            ),
            method::<KeyArgs>(
                "remove",
                "Delete the record of `kind` and `key`; whether it existed.",
            ),
        ];
        if self.hindsight.is_some() {
            methods.push(method::<RecallArgs>(
                "recall",
                "What long-term memory recalls about `query`: `[string]`. Reference only.",
            ));
        }
        methods
    }

    fn call<'a>(&'a self, method: &'a str, args: Vec<Value>) -> HostFuture<'a> {
        Box::pin(self.call(method, args))
    }
}
