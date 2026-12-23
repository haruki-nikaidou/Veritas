//! What a script can call: host objects and their methods, and the VFD
//! classes over a file system.

use crate::declare;
use crate::files::{CLASSES, FileSystem, SHOW};
use crate::namespace::Namespace;
use ai_toolset::TypeSpec;
use std::{future::Future, pin::Pin, sync::Arc};

/// One method of a [`HostObject`].
#[derive(Debug, Clone)]
pub struct MethodSpec {
    /// The method's name, a JavaScript identifier.
    pub name: &'static str,
    /// What the method does, for the model.
    pub description: &'static str,
    /// The method's single argument, if it takes one.
    pub input: Option<TypeSpec>,
    /// What it returns; `None`: any JSON.
    pub output: Option<TypeSpec>,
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
/// `print`: the host objects, with a file system the VFD classes
/// `VirtualFileDescriptor`, `FileVFD` and `DirectoryVFD`, and the
/// namespaces.
#[derive(Clone, Default)]
pub struct Globals {
    pub hosts: Vec<Arc<dyn HostObject>>,
    pub files: Option<Arc<dyn FileSystem>>,
    pub namespaces: Vec<Arc<Namespace>>,
    /// Whether who reads the results sees pictures: scripts then have
    /// `show`, if they have files.
    pub pictures: bool,
}

impl Globals {
    /// Whether a script would reach nothing.
    pub fn is_empty(&self) -> bool {
        self.hosts.is_empty() && self.files.is_none() && self.namespaces.is_empty()
    }

    /// Whether scripts have `show`.
    pub(crate) fn has_show(&self) -> bool {
        self.pictures && self.files.is_some()
    }
}

/// The objects, classes and functions of `globals` as TypeScript
/// declarations, for a system prompt: what each is and the calls it takes.
/// What a method does and the types it names are not in it: a script reads
/// them with `describe`, when it needs them.
pub fn api_index(globals: &Globals) -> String {
    let mut declarations: Vec<String> = globals
        .hosts
        .iter()
        .map(|host| declare::object_line(host.name(), host.description(), &host.methods()))
        .collect();
    if globals.files.is_some() {
        declarations.extend(CLASSES.iter().map(declare::class_line));
    }
    declarations.extend(
        globals
            .namespaces
            .iter()
            .map(|namespace| declare::namespace_line(namespace, globals.files.is_some())),
    );
    if globals.has_show() {
        declarations.push(declare::function(&SHOW));
    }
    declarations.join("\n")
}

/// What a script's `describe(name, depth)` answers: the TypeScript
/// declaration of the object, class, namespace or function `name`, or of
/// what a dotted path leads to in it alone (`object.method`,
/// `namespace.Class.member`), and `depth` levels of the types it names;
/// `None` when nothing has the name.
pub(crate) fn describe(globals: &Globals, name: &str, depth: usize) -> Option<String> {
    if name == SHOW.name && globals.has_show() {
        return Some(declare::function(&SHOW));
    }
    let (object, member) = match name.split_once('.') {
        Some((object, member)) => (object, Some(member)),
        None => (name, None),
    };
    if let Some(namespace) = globals
        .namespaces
        .iter()
        .find(|namespace| namespace.name == object)
    {
        return declare::namespace(namespace, member, globals.files.is_some(), name, depth);
    }
    let Some(host) = globals.hosts.iter().find(|host| host.name() == object) else {
        return CLASSES
            .iter()
            .filter(|_| globals.files.is_some())
            .find(|class| class.name == object)
            .and_then(|class| declare::class(class, member));
    };
    let mut methods = host.methods();
    let description = match member {
        Some(member) => {
            methods.retain(|method| method.name == member);
            if methods.is_empty() {
                return None;
            }
            None
        }
        None => Some(host.description()),
    };
    Some(declare::object(object, description, &methods, name, depth))
}
