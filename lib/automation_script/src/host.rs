//! What a script can call: host objects and their methods, and the VFD
//! classes over a file system.

use crate::files::{CLASSES, ClassSpec, FileSystem};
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

/// What a session's scripts reach besides `console`, `describe` and
/// `print`: the host objects, and with a file system the VFD classes
/// `VirtualFileDescriptor`, `FileVFD` and `DirectoryVFD`.
#[derive(Clone, Default)]
pub struct Globals {
    pub hosts: Vec<Arc<dyn HostObject>>,
    pub files: Option<Arc<dyn FileSystem>>,
}

impl Globals {
    /// Whether a script would reach nothing.
    pub fn is_empty(&self) -> bool {
        self.hosts.is_empty() && self.files.is_none()
    }
}

/// The call a script writes for `method`, without its object: `add(args)`,
/// or `list()` for a method that takes nothing.
fn signature(method: &MethodSpec) -> String {
    let args = if method.params.is_some() { "args" } else { "" };
    format!("{}({args})", method.name)
}

/// One line per object and class of `globals`, for a system prompt: what
/// it is and the calls it takes. What a method does and the schema of its
/// argument are not in it: a script reads them with `describe`, when it
/// needs them.
pub fn api_index(globals: &Globals) -> String {
    let mut out = String::new();
    for host in &globals.hosts {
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
    if globals.files.is_some() {
        for class in &CLASSES {
            let _ = write!(out, "- class {}: {}", class.name, class.summary);
            if !class.methods.is_empty() {
                let calls = class
                    .methods
                    .iter()
                    .map(|method| method.call)
                    .collect::<Vec<_>>()
                    .join(", ");
                let _ = write!(out, " Methods: {calls}");
            }
            out.push('\n');
        }
    }
    out
}

/// What `describe` answers for `class`, or its method `method`.
fn describe_class(class: &ClassSpec, method: Option<&str>) -> Option<serde_json::Value> {
    let reference = |method: &crate::files::ClassMethod| {
        serde_json::json!({
            "method": format!("{}.{}", class.name, method.name),
            "call": method.call,
            "description": method.description,
        })
    };
    match method {
        Some(name) => class
            .methods
            .iter()
            .find(|method| method.name == name)
            .map(reference),
        None => Some(serde_json::json!({
            "class": class.name,
            "description": class.description,
            "methods": class.methods.iter().map(reference).collect::<Vec<_>>(),
        })),
    }
}

/// What a script's `describe(name)` answers: the object or class `name`
/// with every method, or the one method `object.method`; `None` when
/// nothing has the name. `args` is the JSON Schema of a host method's
/// argument, `null` when it takes none; a class method has `call`, how it
/// is called, instead.
pub(crate) fn describe(
    hosts: &[Arc<dyn HostObject>],
    files: bool,
    name: &str,
) -> Option<serde_json::Value> {
    let (object, method) = match name.split_once('.') {
        Some((object, method)) => (object, Some(method)),
        None => (name, None),
    };
    let Some(host) = hosts.iter().find(|host| host.name() == object) else {
        return CLASSES
            .iter()
            .filter(|_| files)
            .find(|class| class.name == object)
            .and_then(|class| describe_class(class, method));
    };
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
