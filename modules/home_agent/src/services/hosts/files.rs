//! `files`: the conversation's file system, by absolute path.

use super::{args, entry, method, no_such_method, thrown};
use crate::services::files::{FilesService, GrantOrigin};
use agent_fs::{FsError, Vfs};
use automation_script::{HostError, HostFuture, HostObject, MethodSpec};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use bytes::Bytes;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use service_storage::services::grant::{GRANT_TTL, GrantAccess};

/// How a file's content travels.
#[derive(Debug, Clone, Copy, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Encoding {
    /// UTF-8 text.
    #[default]
    Utf8,
    /// Any bytes, as base64.
    Base64,
}

#[derive(Deserialize, JsonSchema)]
struct PathArgs {
    /// An absolute path, e.g. `/home/notes.md`.
    path: String,
}

#[derive(Deserialize, JsonSchema)]
struct ReadArgs {
    path: String,
    /// `utf8` (default) or `base64`.
    #[serde(default)]
    encoding: Encoding,
}

#[derive(Deserialize, JsonSchema)]
struct WriteArgs {
    path: String,
    content: String,
    /// How `content` is written: `utf8` (default) or `base64`.
    #[serde(default)]
    encoding: Encoding,
}

#[derive(Deserialize, JsonSchema)]
struct CopyArgs {
    from: String,
    to: String,
}

/// What a grant allows.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Access {
    /// Read a file, or everything under a directory.
    Read,
    /// Create files under a directory.
    Write,
}

#[derive(Deserialize, JsonSchema)]
struct GrantArgs {
    /// An absolute path under /session or /home.
    path: String,
    /// `read` or `write`.
    access: Access,
}

/// The `files` global.
pub struct FilesHost {
    vfs: Vfs,
    files: FilesService,
    origin: GrantOrigin,
}

impl FilesHost {
    pub const fn new(vfs: Vfs, files: FilesService, origin: GrantOrigin) -> Self {
        Self { vfs, files, origin }
    }

    async fn call(&self, method: &str, arguments: Vec<Value>) -> Result<Value, HostError> {
        match method {
            "list" => {
                let PathArgs { path } = args(arguments)?;
                let entries = self.vfs.list(&path).await.map_err(thrown)?;
                Ok(Value::Array(entries.into_iter().map(entry).collect()))
            }
            "stat" => {
                let PathArgs { path } = args(arguments)?;
                let found = self.vfs.stat(&path).await.map_err(thrown)?;
                Ok(found.map_or(Value::Null, entry))
            }
            "read" => {
                let ReadArgs { path, encoding } = args(arguments)?;
                let body = self.vfs.read(&path).await.map_err(thrown)?;
                let size_bytes = body.len();
                let content = match encoding {
                    Encoding::Utf8 => String::from_utf8(body.to_vec()).map_err(|_| {
                        HostError::new("not UTF-8 text: read it with encoding \"base64\"")
                    })?,
                    Encoding::Base64 => STANDARD.encode(&body),
                };
                Ok(json!({ "content": content, "size_bytes": size_bytes }))
            }
            "write" => {
                let WriteArgs {
                    path,
                    content,
                    encoding,
                } = args(arguments)?;
                let body = match encoding {
                    Encoding::Utf8 => Bytes::from(content),
                    Encoding::Base64 => Bytes::from(
                        STANDARD
                            .decode(content.trim())
                            .map_err(|_| HostError::new("content is not base64"))?,
                    ),
                };
                let written = self.vfs.write(&path, body).await.map_err(thrown)?;
                Ok(entry(written))
            }
            "remove" => {
                let PathArgs { path } = args(arguments)?;
                Ok(Value::Bool(self.vfs.remove(&path).await.map_err(thrown)?))
            }
            "copy" => {
                let CopyArgs { from, to } = args(arguments)?;
                let copied = match self.vfs.copy(&from, &to).await {
                    Err(FsError::TooLarge) => self
                        .files
                        .copy_large(self.origin.member, self.origin.session, &from, &to)
                        .await
                        .map_err(thrown)?,
                    other => other.map_err(thrown)?,
                };
                Ok(entry(copied))
            }
            "grant" => {
                let GrantArgs { path, access } = args(arguments)?;
                let access = match access {
                    Access::Read => GrantAccess::Read,
                    Access::Write => GrantAccess::Write,
                };
                let grant = self
                    .files
                    .grant(&self.origin, &path, access)
                    .await
                    .map_err(thrown)?;
                Ok(json!({ "grant": grant, "expires_in_seconds": GRANT_TTL.as_secs() }))
            }
            other => Err(no_such_method(other)),
        }
    }
}

impl HostObject for FilesHost {
    fn name(&self) -> &'static str {
        "files"
    }

    fn description(&self) -> &'static str {
        "Files this conversation may reach, by absolute path: /session, /home and /skills. \
         Nothing else exists."
    }

    fn methods(&self) -> Vec<MethodSpec> {
        vec![
            method::<PathArgs>(
                "list",
                "The files under a mount (`/home`) or a directory, at most 1000: \
                 `[{path, size_bytes, modified}]`.",
            ),
            method::<PathArgs>(
                "stat",
                "File `path`'s entry, or null when it does not exist.",
            ),
            method::<ReadArgs>(
                "read",
                "File `path`'s content: `{content, size_bytes}`. Files over 8 MiB cannot be read.",
            ),
            method::<WriteArgs>(
                "write",
                "Store `content` as file `path`, replacing a file already there. Answers its entry.",
            ),
            method::<PathArgs>("remove", "Delete file `path`; whether it existed."),
            method::<CopyArgs>(
                "copy",
                "Copy file `from` to `to`, replacing a file already there.",
            ),
            method::<GrantArgs>(
                "grant",
                "A token another object's operation takes to reach one file or directory for 15 \
                 minutes: read to let it read a file or everything under a directory, write to \
                 let it create files under a directory. Only /session and /home. Answers \
                 `{grant, expires_in_seconds}`.",
            ),
        ]
    }

    fn call<'a>(&'a self, method: &'a str, args: Vec<Value>) -> HostFuture<'a> {
        Box::pin(self.call(method, args))
    }
}
