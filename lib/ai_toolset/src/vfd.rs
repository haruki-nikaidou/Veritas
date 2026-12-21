//! Files an operation is handed by an agent's script: a `FileVFD` or a
//! `DirectoryVFD`.
//!
//! A script passes a VFD where an operation takes a file. The script
//! runtime hands it on as `{"$vfd": …}`, holding what the agent's file
//! system says the VFD is, and refuses an object of the script's own with
//! that key, so only a VFD arrives in that form. The parameter's type says
//! what the operation does there, [`ReadVfd`] or [`WriteVfd`], and the
//! operation grants itself that access along the call. Its schema carries
//! `x-vfd`, which [`OpSpec::takes_files`](crate::OpSpec::takes_files)
//! finds. An MCP client has no script runtime and no files, so `mcp` serves
//! no operation that takes one.

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::Value;
use std::borrow::Cow;

/// The key a VFD is handed on under.
pub const VFD_KEY: &str = "$vfd";

/// The schema keyword of a VFD parameter: `read` or `write`.
pub(crate) const VFD_KEYWORD: &str = "x-vfd";

/// A parameter taking a `FileVFD` or `DirectoryVFD` the operation reads: a
/// file, or everything under a directory. `T` is what the operation decodes
/// it as.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct ReadVfd<T>(pub T);

/// A parameter taking a `DirectoryVFD` the operation creates files under.
/// `T` is what the operation decodes it as.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct WriteVfd<T>(pub T);

impl<T> JsonSchema for ReadVfd<T> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "ReadVfd".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "A FileVFD or DirectoryVFD, which the operation reads.",
            "x-vfd": "read",
        })
    }
}

impl<T> JsonSchema for WriteVfd<T> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "WriteVfd".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "A DirectoryVFD, which the operation creates files under.",
            "x-vfd": "write",
        })
    }
}

/// Whether `schema` has a VFD parameter anywhere.
pub(crate) fn has_vfd(schema: &Value) -> bool {
    match schema {
        Value::Object(object) => object.contains_key(VFD_KEYWORD) || object.values().any(has_vfd),
        Value::Array(items) => items.iter().any(has_vfd),
        _ => false,
    }
}
