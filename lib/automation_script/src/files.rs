//! What the VFD classes run on: the embedder's [`FileSystem`].

use crate::host::HostError;
use bytes::Bytes;
use serde_json::Value;
use std::{future::Future, pin::Pin};

/// The future a [`FileSystem`] call returns.
pub type FileFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, HostError>> + Send + 'a>>;

/// What a path names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    /// A file; `modified` is an RFC 3339 time.
    File {
        size_bytes: u64,
        modified: String,
    },
    Directory,
}

/// One entry of a directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Child {
    /// Its canonical path.
    pub path: String,
    pub directory: bool,
}

/// The files a session's scripts reach through `FileVFD` and
/// `DirectoryVFD`. A VFD keeps nothing but its canonical path, so every
/// method is handed that path; each error is what the script's `Error`
/// says.
pub trait FileSystem: Send + Sync + 'static {
    /// `path` in its canonical form when it can name a file (`directory`
    /// false) or a directory; it looks nothing up.
    fn canonical(&self, path: &str, directory: bool) -> Result<String, HostError>;

    /// Whether what `path` names can be handed to a tool: the VFD's
    /// `canSend`.
    fn can_send(&self, path: &str) -> bool;

    /// What a host object or a toolset operation is handed for the VFD
    /// `path`, under `ai_toolset::VFD_KEY`; refused unless
    /// [`can_send`](Self::can_send).
    fn send(&self, path: &str, directory: bool) -> Result<Value, HostError>;

    /// What `path` names, if anything.
    fn stat<'a>(&'a self, path: &'a str) -> FileFuture<'a, Option<Node>>;

    /// Make directory `path` exist: nothing when it does, refused where
    /// none can be made (a file there, a read-only place).
    fn make_dir<'a>(&'a self, path: &'a str) -> FileFuture<'a, ()>;

    /// What directory `path` holds directly.
    fn list<'a>(&'a self, path: &'a str) -> FileFuture<'a, Vec<Child>>;

    /// File `path`'s content; refused, before it is read, when it holds
    /// more than `max_bytes`.
    fn read<'a>(&'a self, path: &'a str, max_bytes: u64) -> FileFuture<'a, Bytes>;

    /// Store `body` as file `path`, replacing a file there.
    fn write<'a>(&'a self, path: &'a str, body: Bytes) -> FileFuture<'a, ()>;

    /// Copy file `from` to file `to`, replacing a file there.
    fn copy<'a>(&'a self, from: &'a str, to: &'a str) -> FileFuture<'a, ()>;

    /// Delete file `path`; whether it existed.
    fn remove<'a>(&'a self, path: &'a str) -> FileFuture<'a, bool>;

    /// A grant token on `path` for work one call does not cover: reading it,
    /// or (`write`) creating files under the directory.
    fn grant<'a>(&'a self, path: &'a str, directory: bool, write: bool) -> FileFuture<'a, String>;
}

/// One method of a VFD class, for `describe` and the index.
pub(crate) struct ClassMethod {
    pub name: &'static str,
    /// How it is called, without the receiver: `write(data)`.
    pub call: &'static str,
    pub description: &'static str,
}

/// A VFD class, for `describe` and the index.
pub(crate) struct ClassSpec {
    pub name: &'static str,
    /// Its line in the index.
    pub summary: &'static str,
    pub description: &'static str,
    pub methods: &'static [ClassMethod],
}

/// The classes a session with a [`FileSystem`] has.
pub(crate) const CLASSES: [ClassSpec; 3] = [
    ClassSpec {
        name: "VirtualFileDescriptor",
        summary: "The base of FileVFD and DirectoryVFD: readonly `path`, and readonly \
                  `canSend`, whether a tool can be given it.",
        description: "A file or directory. Its readonly `path` is where it is; its readonly \
                      `canSend` says whether a tool can be given it. Build a FileVFD or a \
                      DirectoryVFD; `instanceof VirtualFileDescriptor` holds for both.",
        methods: &[],
    },
    ClassSpec {
        name: "FileVFD",
        summary: "A file: `new FileVFD(path)`. Pass it where a tool takes a file.",
        description: "A file. `new FileVFD(path, {create})`: `create` (default true) skips the \
                      check that the file exists, which its first `write` creates; with \
                      `create: false` it throws unless the file exists. Pass it where a tool \
                      takes a file.",
        methods: &[
            ClassMethod {
                name: "read",
                call: "read()",
                description: "The content, a Uint8Array. Files over 8 MiB, or that would take \
                              the script past its memory, cannot be read.",
            },
            ClassMethod {
                name: "readText",
                call: "readText()",
                description: "The content as a string; throws unless it is UTF-8.",
            },
            ClassMethod {
                name: "write",
                call: "write(data)",
                description: "Store `data`, a Uint8Array or a string (as UTF-8), replacing \
                              the content.",
            },
            ClassMethod {
                name: "stat",
                call: "stat()",
                description: "`{size_bytes, modified}`; throws when the file does not exist.",
            },
            ClassMethod {
                name: "copyTo",
                call: "copyTo(target)",
                description: "Copy it into the DirectoryVFD `target` under its own name, or \
                              to the FileVFD `target`, replacing a file there. Answers the \
                              copy, a FileVFD. Works for files of any size.",
            },
            ClassMethod {
                name: "remove",
                call: "remove()",
                description: "Delete it; whether it existed.",
            },
            ClassMethod {
                name: "grantRead",
                call: "grantRead()",
                description: "A read grant token on it for 15 minutes, for work one call does \
                              not cover. A tool given the FileVFD itself needs none.",
            },
        ],
    },
    ClassSpec {
        name: "DirectoryVFD",
        summary: "A directory: `new DirectoryVFD(path)`, created when missing. Pass it where \
                  a tool takes a directory.",
        description: "A directory. `new DirectoryVFD(path, {create})`: `create` (default true) \
                      creates it when it does not exist, and throws where it cannot; with \
                      `create: false` it throws unless the directory exists. Pass it where a \
                      tool takes a directory.",
        methods: &[
            ClassMethod {
                name: "list",
                call: "list()",
                description: "What it holds directly: FileVFDs and DirectoryVFDs, at most \
                              1000 files looked at.",
            },
            ClassMethod {
                name: "file",
                call: "file(name)",
                description: "The FileVFD `name` in it; nothing is looked up.",
            },
            ClassMethod {
                name: "dir",
                call: "dir(name)",
                description: "The DirectoryVFD `name` in it, created when it does not exist.",
            },
            ClassMethod {
                name: "write",
                call: "write(name, data)",
                description: "Store `data`, a Uint8Array or a string, as the file `name` in it. \
                              Answers the FileVFD.",
            },
            ClassMethod {
                name: "grantRead",
                call: "grantRead()",
                description: "A read grant token on everything under it for 15 minutes, for \
                              work one call does not cover.",
            },
            ClassMethod {
                name: "grantWrite",
                call: "grantWrite()",
                description: "A write grant token to create files under it for 15 minutes, \
                              for work one call does not cover.",
            },
        ],
    },
];
