//! What a script can call: host objects and their methods.

use std::{fmt::Write as _, future::Future, pin::Pin, sync::Arc};

/// One method of a [`HostObject`].
#[derive(Debug, Clone)]
pub struct MethodSpec {
    /// The method's name, a JavaScript identifier.
    pub name: &'static str,
    /// What the method does, for the model.
    pub description: &'static str,
    /// JSON Schema of the method's single argument, if it takes one.
    pub params: Option<serde_json::Value>,
}

/// A host call's failure; the script sees it as a catchable `Error`.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct HostError {
    /// The message the script's `Error` carries.
    pub message: String,
}

impl HostError {
    /// A host error with `message`.
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// The future a host call returns.
pub type HostFuture<'a> =
    Pin<Box<dyn Future<Output = Result<serde_json::Value, HostError>> + Send + 'a>>;

/// A global object whose methods run on the host.
pub trait HostObject: Send + Sync + 'static {
    /// The global's name, e.g. `torrents`.
    fn name(&self) -> &'static str;
    /// What the object is for.
    fn description(&self) -> &'static str;
    /// The methods the object exposes.
    fn methods(&self) -> Vec<MethodSpec>;
    /// Calls `method` with the script's arguments converted to JSON.
    fn call<'a>(&'a self, method: &'a str, args: Vec<serde_json::Value>) -> HostFuture<'a>;
}

/// The call a script writes for `method`, without its object: `add(args)`,
/// or `list()` for a method that takes nothing.
fn signature(method: &MethodSpec) -> String {
    let args = if method.params.is_some() { "args" } else { "" };
    format!("{}({args})", method.name)
}

/// One line per object of `hosts`, for a system prompt: what the object is
/// and the calls it takes. What a method does and the schema of its argument
/// are not in it: a script reads them with `describe`, when it needs them.
pub fn api_index(hosts: &[Arc<dyn HostObject>]) -> String {
    let mut out = String::new();
    for host in hosts {
        let methods = host
            .methods()
            .iter()
            .map(signature)
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(
            out,
            "- {}: {} Methods: {methods}",
            host.name(),
            host.description()
        );
    }
    out
}

/// What a script's `describe(name)` answers: the object `name` with every
/// method, or the one method `object.method`; `None` when nothing has the
/// name. `args` is the JSON Schema of a method's argument, `null` when it
/// takes none.
pub(crate) fn describe(hosts: &[Arc<dyn HostObject>], name: &str) -> Option<serde_json::Value> {
    let (object, method) = match name.split_once('.') {
        Some((object, method)) => (object, Some(method)),
        None => (name, None),
    };
    let host = hosts.iter().find(|host| host.name() == object)?;
    let reference = |spec: &MethodSpec| {
        serde_json::json!({
            "method": format!("{object}.{}", spec.name),
            "description": spec.description,
            "args": spec.params,
        })
    };
    let methods = host.methods();
    match method {
        Some(method) => methods
            .iter()
            .find(|spec| spec.name == method)
            .map(reference),
        None => Some(serde_json::json!({
            "object": object,
            "description": host.description(),
            "methods": methods.iter().map(reference).collect::<Vec<_>>(),
        })),
    }
}
