//! The transport's say before an operation runs.

use crate::spec::Effect;
use crate::toolset::ToolFuture;
use serde_json::Value;

/// One call of an operation, as an [`Approver`] sees it.
#[derive(Debug, Clone, Copy)]
pub struct OpCall<'a> {
    pub toolset: &'static str,
    pub op: &'static str,
    pub effect: Effect,
    /// The argument as the transport was given it.
    pub args: &'a Value,
}

/// Asked before every operation runs, once its argument is decoded and its
/// rule proven. [`Toolset::call`](crate::Toolset::call) takes one, so no
/// transport runs an operation without saying who approves it.
///
/// An approver must refuse an [`Effect::Destroy`] call the member has not
/// approved, unless the transport's client asks its user before every call
/// itself (`mcp`). `Err` refuses the call; the model reads the error.
pub trait Approver: Send + Sync {
    fn approve<'a>(&'a self, call: OpCall<'a>) -> ToolFuture<'a, ()>;
}
