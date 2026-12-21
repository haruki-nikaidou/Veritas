//! What the transports see of a module's operations, and run them through.

use crate::approval::Approver;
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

    /// The caller does not satisfy the operation's rule.
    pub const fn permission_denied() -> Self {
        Self(Cow::Borrowed("permission denied"))
    }

    /// The caller satisfies the rule only once it signs in again.
    pub const fn step_up_required() -> Self {
        Self(Cow::Borrowed("this operation needs a recent sign-in"))
    }

    /// Not the caller's fault; whoever returns it logs the reason.
    pub const fn internal() -> Self {
        Self(Cow::Borrowed("internal error"))
    }
}

/// The future of a [`Toolset`] method.
pub type ToolFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, ToolError>> + Send + 'a>>;

pub(crate) mod sealed {
    /// Only [`crate::toolset()`] makes a [`Toolset`](super::Toolset).
    pub trait Sealed {}
}

/// One named group of a module's operations, as a transport runs them.
///
/// A module never implements it: it writes a [`Toolbox`](crate::Toolbox)
/// and its [`Operation`](crate::Operation)s, and [`toolset`](crate::toolset())
/// turns them into the only implementation there is. That one decodes the
/// argument, proves the operation's rule, asks the [`Approver`], and only
/// then runs the operation, so no operation runs unchecked.
pub trait Toolset: sealed::Sealed + Send + Sync + 'static {
    /// The group's name: one lowercase word, unique among the toolsets
    /// (`torrents`). A script's global, and the prefix of the MCP tools.
    fn namespace(&self) -> &'static str;

    /// What the group is about, for the model.
    fn description(&self) -> &'static str;

    /// Every operation, whoever asks.
    fn ops(&self) -> &[OpSpec];

    /// The permission gate: the names of the operations `caller` may use
    /// now, each asked of its rule's [`Scope`](crate::Scope).
    ///
    /// It decides what a model is shown, not what a caller may do:
    /// [`call`](Self::call) proves the rule whatever this answered.
    fn permitted<'a>(&'a self, caller: &'a Caller) -> ToolFuture<'a, Vec<&'static str>>;

    /// Run operation `op` as `caller` with `args`, its argument (`null`
    /// when the transport was given none), once its rule is proven and
    /// `approver` admitted the call.
    fn call<'a>(
        &'a self,
        caller: &'a Caller,
        op: &'a str,
        args: Value,
        approver: &'a dyn Approver,
    ) -> ToolFuture<'a, Value>;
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
pub(crate) fn decode<T: DeserializeOwned>(args: &Value) -> Result<T, ToolError> {
    let decoded = if args.is_null() {
        T::deserialize(&Value::Object(Map::new()))
    } else {
        T::deserialize(args)
    };
    decoded.map_err(|_| ToolError::invalid_arguments())
}

/// `value` as an operation's result.
pub(crate) fn encode(value: impl Serialize) -> Result<Value, ToolError> {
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
        assert_eq!(decode::<Page>(&Value::Null), Ok(Page { size: None }));
        assert_eq!(
            decode::<Page>(&serde_json::json!({ "size": "many" })),
            Err(ToolError::invalid_arguments())
        );
    }
}
