//! A module's operations, and what the transports share to run them.

use crate::spec::OpSpec;
use rebac::Caller;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::borrow::Cow;
use std::pin::Pin;
use std::sync::Arc;

/// Why an operation failed, in words for the model: the kind of a refusal,
/// never the reason behind an internal failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct ToolError(Cow<'static, str>);

impl ToolError {
    pub fn new(message: impl Into<Cow<'static, str>>) -> Self {
        Self(message.into())
    }

    /// The argument is not what the operation's schema asks for.
    pub const fn invalid_arguments() -> Self {
        Self(Cow::Borrowed("invalid arguments"))
    }

    /// The toolset has no operation of that name.
    pub const fn no_such_operation() -> Self {
        Self(Cow::Borrowed("no such operation"))
    }

    /// Not the caller's fault; whoever returns it logs the reason.
    pub const fn internal() -> Self {
        Self(Cow::Borrowed("internal error"))
    }
}

/// The future of a [`Toolset`] method.
pub type ToolFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, ToolError>> + Send + 'a>>;

/// One named group of a module's operations, each an adapter like a gRPC
/// handler, run as the caller the transport authenticated: decode the
/// argument, prove the caller's permission, call the service, encode the
/// result.
pub trait Toolset: Send + Sync + 'static {
    /// The group's name: one lowercase word, unique among the toolsets
    /// (`torrents`). A script's global, and the prefix of the MCP tools.
    fn namespace(&self) -> &'static str;

    /// What the group is about, for the model.
    fn description(&self) -> &'static str;

    /// Every operation, whoever asks.
    fn ops(&self) -> &[OpSpec];

    /// The permission gate: the names of the operations `caller` may use
    /// now. An operation whose rule is about an object its argument names
    /// is listed when the caller could satisfy it for some object.
    ///
    /// It decides what a model is shown, not what a caller may do:
    /// [`call`](Self::call) proves the permission whatever this answered.
    fn permitted<'a>(&'a self, caller: &'a Caller) -> ToolFuture<'a, Vec<&'static str>>;

    /// Run operation `op` as `caller` with `args`, its argument (`null`
    /// when the transport was given none).
    fn call<'a>(&'a self, caller: &'a Caller, op: &'a str, args: Value) -> ToolFuture<'a, Value>;
}

/// Every module's toolsets, as `app-server` hands them to the transports.
#[derive(Clone, Default)]
pub struct Toolsets(Arc<[Arc<dyn Toolset>]>);

impl Toolsets {
    pub fn new(toolsets: Vec<Arc<dyn Toolset>>) -> Self {
        Self(toolsets.into())
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Arc<dyn Toolset>> {
        self.0.iter()
    }
}

/// An operation's argument as `T`. No argument reads as `{}`, so a `T`
/// whose fields are all optional needs none.
pub fn decode<T: DeserializeOwned>(args: Value) -> Result<T, ToolError> {
    let args = if args.is_null() {
        Value::Object(Map::new())
    } else {
        args
    };
    serde_json::from_value(args).map_err(|_| ToolError::invalid_arguments())
}

/// `value` as an operation's result.
pub fn encode(value: impl Serialize) -> Result<Value, ToolError> {
    serde_json::to_value(value).map_err(|error| {
        tracing::error!(%error, "an AI operation's result did not serialize");
        ToolError::internal()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, PartialEq, Deserialize)]
    struct Page {
        size: Option<u32>,
    }

    #[test]
    fn no_argument_reads_as_an_empty_object() {
        assert_eq!(decode::<Page>(Value::Null), Ok(Page { size: None }));
        assert_eq!(
            decode::<Page>(serde_json::json!({ "size": "many" })),
            Err(ToolError::invalid_arguments())
        );
    }
}
