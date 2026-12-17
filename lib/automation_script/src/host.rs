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

/// Markdown reference of `hosts` for a system prompt.
pub fn api_reference(hosts: &[Arc<dyn HostObject>]) -> String {
    let mut out = String::new();
    for host in hosts {
        let name = host.name();
        let _ = writeln!(out, "## {name} — {}", host.description());
        for method in host.methods() {
            let args = if method.params.is_some() { "args" } else { "" };
            let _ = writeln!(
                out,
                "- {name}.{}({args}): {}",
                method.name, method.description
            );
            if let Some(params) = &method.params {
                let _ = writeln!(out, "  args schema: {params}");
            }
        }
    }
    out
}
