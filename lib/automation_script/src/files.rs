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

    /// Delete directory `path` with everything under it; whether it
    /// existed.
    fn remove_dir<'a>(&'a self, path: &'a str) -> FileFuture<'a, bool>;

    /// A grant token on `path` for work one call does not cover: reading it,
    /// or (`write`) creating files under the directory.
    fn grant<'a>(&'a self, path: &'a str, directory: bool, write: bool) -> FileFuture<'a, String>;
}

/// One member of a VFD class, for `describe` and the index.
pub(crate) struct ClassMember {
    pub name: &'static str,
    /// Its TypeScript declaration.
    pub signature: &'static str,
    pub description: &'static str,
}

/// A function that is no method, for `describe` and the index.
pub(crate) struct FunctionSpec {
    pub name: &'static str,
    /// Its TypeScript declaration.
    pub signature: &'static str,
    pub description: &'static str,
}

/// What shows a picture, in a session whose reader sees them.
pub(crate) const SHOW: FunctionSpec = FunctionSpec {
    name: "show",
    signature: "function show(name: string, file: FileVFD, options?: { title_card?: boolean }): Promise<void>",
    description: "Look at the picture in `file` (JPEG, PNG, GIF or WebP): you see it beside the \
                  script's answer, whose `pictures` lists the name and path of each, in order. \
                  `title_card` (default false) writes the file's path on the picture, white on \
                  black in its top left corner; set it when you show more than one, to tell them \
                  apart. You see a picture until your reply ends, and only when the script does \
                  not throw. At most 32 in one reply.",
};

/// A VFD class, for `describe` and the index.
pub(crate) struct ClassSpec {
    pub name: &'static str,
    /// What its TypeScript declaration starts with.
    pub head: &'static str,
    pub description: &'static str,
    pub members: &'static [ClassMember],
}

/// The classes a session with a [`FileSystem`] has.
pub(crate) const CLASSES: [ClassSpec; 3] = [
    ClassSpec {
        name: "VirtualFileDescriptor",
        head: "abstract class VirtualFileDescriptor",
        description: "A file or directory: a FileVFD or a DirectoryVFD.",
        members: &[
            ClassMember {
                name: "path",
                signature: "readonly path: string",
                description: "Where it is.",
            },
            ClassMember {
                name: "canSend",
                signature: "readonly canSend: boolean",
                description: "Whether a tool can be given it.",
            },
        ],
    },
    ClassSpec {
        name: "FileVFD",
        head: "class FileVFD extends VirtualFileDescriptor",
        description: "A file. Pass it where a tool takes a file.",
        members: &[
            ClassMember {
                name: "constructor",
                signature: "constructor(path: string, options?: { create?: boolean })",
                description: "`create` (default true) skips the check that the file exists, \
                              which its first `write` creates; with `create: false` it throws \
                              unless the file exists.",
            },
            ClassMember {
                name: "read",
                signature: "read(): Promise<Uint8Array>",
                description: "The content. Files over 8 MiB, or that would take the script past \
                              its memory, cannot be read.",
            },
            ClassMember {
                name: "readText",
                signature: "readText(): Promise<string>",
                description: "The content as text; throws unless it is UTF-8.",
            },
            ClassMember {
                name: "write",
                signature: "write(data: Uint8Array | string): Promise<void>",
                description: "Store `data`, a string as UTF-8, replacing the content.",
            },
            ClassMember {
                name: "stat",
                signature: "stat(): Promise<{ size_bytes: integer; modified: string }>",
                description: "Throws when the file does not exist.",
            },
            ClassMember {
                name: "copyTo",
                signature: "copyTo(target: DirectoryVFD | FileVFD): Promise<FileVFD>",
                description: "Copy it into the directory `target` under its own name, or to the \
                              file `target`, replacing a file there. Answers the copy. Works \
                              for files of any size.",
            },
            ClassMember {
                name: "remove",
                signature: "remove(): Promise<boolean>",
                description: "Delete it; whether it existed.",
            },
            ClassMember {
                name: "grantRead",
                signature: "grantRead(): Promise<string>",
                description: "A read grant token on it for 15 minutes, for work one call does \
                              not cover. A tool given the FileVFD itself needs none.",
            },
        ],
    },
    ClassSpec {
        name: "DirectoryVFD",
        head: "class DirectoryVFD extends VirtualFileDescriptor",
        description: "A directory. Pass it where a tool takes a directory.",
        members: &[
            ClassMember {
                name: "constructor",
                signature: "constructor(path: string, options?: { create?: boolean })",
                description: "`create` (default true) creates it when it does not exist, and \
                              throws where it cannot; with `create: false` it throws unless the \
                              directory exists.",
            },
            ClassMember {
                name: "list",
                signature: "list(): Promise<Array<FileVFD | DirectoryVFD>>",
                description: "What it holds directly, at most 1000 files looked at.",
            },
            ClassMember {
                name: "file",
                signature: "file(name: string): FileVFD",
                description: "The file `name` in it; nothing is looked up.",
            },
            ClassMember {
                name: "dir",
                signature: "dir(name: string): Promise<DirectoryVFD>",
                description: "The directory `name` in it, created when it does not exist.",
            },
            ClassMember {
                name: "write",
                signature: "write(name: string, data: Uint8Array | string): Promise<FileVFD>",
                description: "Store `data`, a string as UTF-8, as the file `name` in it.",
            },
            ClassMember {
                name: "remove",
                signature: "remove(): Promise<boolean>",
                description: "Delete it with every file and directory under it, which cannot be \
                              undone; whether it existed.",
            },
            ClassMember {
                name: "grantRead",
                signature: "grantRead(): Promise<string>",
                description: "A read grant token on everything under it for 15 minutes, for \
                              work one call does not cover.",
            },
            ClassMember {
                name: "grantWrite",
                signature: "grantWrite(): Promise<string>",
                description: "A write grant token to create files under it for 15 minutes, \
                              for work one call does not cover.",
            },
        ],
    },
];
