//! # `agent_fs`: the files an agent may reach
//!
//! An agent names a file by an absolute path, `/<mount>/<path>`, and reaches
//! it only through a [`Vfs`]: the mounts it was handed, each a [`Mount`]
//! some module offers. Nothing outside them can be named, and a path never
//! leaves its mount: its segments are made only of `A-Z a-z 0-9 . _ -` and
//! are never `.` or `..`, so every path also maps to an object key.
//!
//! This crate is the contract only, as `ai_toolset` is for operations: a
//! module offers a mount without depending on the agent that uses it.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

use bytes::Bytes;
use std::pin::Pin;
use std::sync::Arc;
use time::PrimitiveDateTime;

/// The largest file, in bytes.
pub const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;
/// The longest path, in bytes.
pub const MAX_PATH_BYTES: usize = 400;
/// The most files one listing answers.
pub const MAX_LIST: u32 = 1000;
/// The longest name [`safe_name`] makes, in bytes.
const MAX_NAME_BYTES: usize = 100;

/// What an agent may do under a mount.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    ReadOnly,
    ReadWrite,
}

/// A file as its mount knows it; `rel` is relative to the mount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileMeta {
    pub rel: String,
    pub size_bytes: u64,
    /// UTC.
    pub modified: PrimitiveDateTime,
}

/// A file by its absolute path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub size_bytes: u64,
    /// UTC.
    pub modified: PrimitiveDateTime,
}

/// Why a file operation failed; its text is what the agent is told.
#[derive(Debug, thiserror::Error)]
pub enum FsError {
    #[error("no such file")]
    NotFound,
    #[error("the path is outside what this session may reach")]
    NoSuchMount,
    #[error("/{0} is read-only")]
    ReadOnly(&'static str),
    #[error("invalid path: {0}")]
    InvalidPath(&'static str),
    #[error("the file is larger than 8 MiB")]
    TooLarge,
    #[error("the storage limit is reached")]
    NoSpace,
    #[error("file storage is unavailable")]
    Unavailable,
}

/// The future a mount's operation returns.
pub type FsFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, FsError>> + Send + 'a>>;

/// Files under one root. Every `rel` it is given passed [`parse`].
pub trait Mount: Send + Sync + 'static {
    /// File `rel`, if it exists.
    fn stat<'a>(&'a self, rel: &'a str) -> FsFuture<'a, Option<FileMeta>>;
    /// The files whose `rel` starts with `prefix` (empty, or ending in
    /// `/`), by `rel`, at most `limit`.
    fn list<'a>(&'a self, prefix: &'a str, limit: u32) -> FsFuture<'a, Vec<FileMeta>>;
    /// File `rel`'s content, if it exists.
    fn read<'a>(&'a self, rel: &'a str) -> FsFuture<'a, Option<Bytes>>;
    /// Store `body` as `rel`, replacing a file already there.
    fn write<'a>(&'a self, rel: &'a str, body: Bytes) -> FsFuture<'a, FileMeta>;
    /// Delete file `rel`; whether it existed.
    fn remove<'a>(&'a self, rel: &'a str) -> FsFuture<'a, bool>;
}

/// A mount under its name.
pub struct MountPoint {
    /// The first segment of the paths it holds.
    pub name: &'static str,
    /// What it holds, for the agent.
    pub description: &'static str,
    pub access: Access,
    pub mount: Arc<dyn Mount>,
}

/// The files one agent may reach: exactly its mounts.
#[derive(Clone)]
pub struct Vfs {
    mounts: Arc<[MountPoint]>,
}

impl Vfs {
    pub fn new(mounts: Vec<MountPoint>) -> Self {
        Self {
            mounts: mounts.into(),
        }
    }

    /// The mounts, in the order they were given.
    pub fn mounts(&self) -> &[MountPoint] {
        &self.mounts
    }

    /// File `path`'s entry, if it exists.
    pub async fn stat(&self, path: &str) -> Result<Option<Entry>, FsError> {
        let (point, rel) = self.file(path)?;
        Ok(point
            .mount
            .stat(rel)
            .await?
            .map(|meta| entry(point.name, meta)))
    }

    /// The files under `path`, a mount or a directory under it, by path.
    pub async fn list(&self, path: &str) -> Result<Vec<Entry>, FsError> {
        let (point, rel) = self.resolve(path)?;
        let prefix = if rel.is_empty() {
            String::new()
        } else {
            format!("{rel}/")
        };
        Ok(point
            .mount
            .list(&prefix, MAX_LIST)
            .await?
            .into_iter()
            .map(|meta| entry(point.name, meta))
            .collect())
    }

    /// File `path`'s content; [`FsError::NotFound`] when it does not exist,
    /// [`FsError::TooLarge`] over [`MAX_FILE_BYTES`], before reading it.
    pub async fn read(&self, path: &str) -> Result<Bytes, FsError> {
        let (point, rel) = self.file(path)?;
        let meta = point.mount.stat(rel).await?.ok_or(FsError::NotFound)?;
        if meta.size_bytes > MAX_FILE_BYTES as u64 {
            return Err(FsError::TooLarge);
        }
        point.mount.read(rel).await?.ok_or(FsError::NotFound)
    }

    /// Store `body` as `path`, replacing a file already there.
    pub async fn write(&self, path: &str, body: Bytes) -> Result<Entry, FsError> {
        let (point, rel) = self.writable(path)?;
        if body.len() > MAX_FILE_BYTES {
            return Err(FsError::TooLarge);
        }
        let meta = point.mount.write(rel, body).await?;
        Ok(entry(point.name, meta))
    }

    /// Delete file `path`; whether it existed.
    pub async fn remove(&self, path: &str) -> Result<bool, FsError> {
        let (point, rel) = self.writable(path)?;
        point.mount.remove(rel).await
    }

    /// Copy file `from` to `to`, replacing a file already there.
    pub async fn copy(&self, from: &str, to: &str) -> Result<Entry, FsError> {
        self.writable(to)?;
        let body = self.read(from).await?;
        self.write(to, body).await
    }

    /// `path`'s mount and the rest of it.
    fn resolve<'p>(&self, path: &'p str) -> Result<(&MountPoint, &'p str), FsError> {
        let (name, rel) = parse(path)?;
        let point = self
            .mounts
            .iter()
            .find(|point| point.name == name)
            .ok_or(FsError::NoSuchMount)?;
        Ok((point, rel))
    }

    /// [`resolve`](Self::resolve) for a path that names a file.
    fn file<'p>(&self, path: &'p str) -> Result<(&MountPoint, &'p str), FsError> {
        let (point, rel) = self.resolve(path)?;
        if rel.is_empty() {
            return Err(FsError::InvalidPath("a file path is needed"));
        }
        Ok((point, rel))
    }

    /// [`file`](Self::file) on a mount the agent may write to.
    fn writable<'p>(&self, path: &'p str) -> Result<(&MountPoint, &'p str), FsError> {
        let (point, rel) = self.file(path)?;
        if point.access == Access::ReadOnly {
            return Err(FsError::ReadOnly(point.name));
        }
        Ok((point, rel))
    }
}

/// `meta` of mount `name` as an entry.
fn entry(name: &str, meta: FileMeta) -> Entry {
    Entry {
        path: format!("/{name}/{}", meta.rel),
        size_bytes: meta.size_bytes,
        modified: meta.modified,
    }
}

/// Whether `byte` may appear in a path segment.
const fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')
}

/// `path` split into its mount's name and the rest (empty for the mount
/// itself). One trailing `/` is ignored.
pub fn parse(path: &str) -> Result<(&str, &str), FsError> {
    let Some(rest) = path.strip_prefix('/') else {
        return Err(FsError::InvalidPath("must start with /"));
    };
    if path.len() > MAX_PATH_BYTES {
        return Err(FsError::InvalidPath("too long"));
    }
    let rest = rest.strip_suffix('/').unwrap_or(rest);
    for segment in rest.split('/') {
        if segment.is_empty() {
            return Err(FsError::InvalidPath("empty segment"));
        }
        if segment == "." || segment == ".." {
            return Err(FsError::InvalidPath(". and .. are not allowed"));
        }
        if !segment.bytes().all(is_name_byte) {
            return Err(FsError::InvalidPath(
                "only letters, digits, . _ - are allowed",
            ));
        }
    }
    Ok(rest.split_once('/').unwrap_or((rest, "")))
}

/// `name` made a path segment: every character outside `A-Z a-z 0-9 . _ -`
/// becomes `_`, leading dots are dropped, at most 100 bytes, `file` when
/// nothing is left.
pub fn safe_name(name: &str) -> String {
    let mapped: String = name
        .chars()
        .map(|c| {
            if c.is_ascii() && is_name_byte(c as u8) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = mapped.trim_start_matches('.');
    // Every character is ASCII now, so any byte index is a boundary.
    let cut = &trimmed[..trimmed.len().min(MAX_NAME_BYTES)];
    if cut.is_empty() {
        "file".to_owned()
    } else {
        cut.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const AT: PrimitiveDateTime = PrimitiveDateTime::MIN;

    /// Files in memory, counting the writes it is asked to do.
    #[derive(Default)]
    struct Memory {
        files: Mutex<BTreeMap<String, Bytes>>,
        writes: AtomicUsize,
    }

    impl Memory {
        fn meta(rel: &str, body: &Bytes) -> FileMeta {
            FileMeta {
                rel: rel.to_owned(),
                size_bytes: body.len() as u64,
                modified: AT,
            }
        }

        fn files(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Bytes>> {
            self.files
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        }
    }

    impl Mount for Memory {
        fn stat<'a>(&'a self, rel: &'a str) -> FsFuture<'a, Option<FileMeta>> {
            Box::pin(async move { Ok(self.files().get(rel).map(|body| Self::meta(rel, body))) })
        }

        fn list<'a>(&'a self, prefix: &'a str, limit: u32) -> FsFuture<'a, Vec<FileMeta>> {
            Box::pin(async move {
                Ok(self
                    .files()
                    .iter()
                    .filter(|(rel, _)| rel.starts_with(prefix))
                    .take(limit as usize)
                    .map(|(rel, body)| Self::meta(rel, body))
                    .collect())
            })
        }

        fn read<'a>(&'a self, rel: &'a str) -> FsFuture<'a, Option<Bytes>> {
            Box::pin(async move { Ok(self.files().get(rel).cloned()) })
        }

        fn write<'a>(&'a self, rel: &'a str, body: Bytes) -> FsFuture<'a, FileMeta> {
            Box::pin(async move {
                self.writes.fetch_add(1, Ordering::SeqCst);
                let meta = Self::meta(rel, &body);
                self.files().insert(rel.to_owned(), body);
                Ok(meta)
            })
        }

        fn remove<'a>(&'a self, rel: &'a str) -> FsFuture<'a, bool> {
            Box::pin(async move { Ok(self.files().remove(rel).is_some()) })
        }
    }

    fn point(name: &'static str, access: Access, mount: Arc<Memory>) -> MountPoint {
        MountPoint {
            name,
            description: "Test files.",
            access,
            mount,
        }
    }

    #[test]
    fn parse_splits_off_the_mount() {
        assert_eq!(parse("/a").unwrap(), ("a", ""));
        assert_eq!(parse("/a/").unwrap(), ("a", ""));
        assert_eq!(parse("/a/b/c.txt").unwrap(), ("a", "b/c.txt"));
        assert_eq!(parse("/a/b/").unwrap(), ("a", "b"));
    }

    #[test]
    fn parse_refuses_what_could_leave_a_mount() {
        let refusal = |path: &str| match parse(path) {
            Err(FsError::InvalidPath(why)) => why,
            other => unreachable!("{path:?} was not refused: {other:?}"),
        };
        assert_eq!(refusal("a/b"), "must start with /");
        assert_eq!(refusal(&format!("/{}", "a".repeat(400))), "too long");
        assert_eq!(refusal("/"), "empty segment");
        assert_eq!(refusal("/a//b"), "empty segment");
        assert_eq!(refusal("/a/b//"), "empty segment");
        assert_eq!(refusal("/a/../b"), ". and .. are not allowed");
        assert_eq!(refusal("/a/./b"), ". and .. are not allowed");
        assert_eq!(refusal("/a/b c"), "only letters, digits, . _ - are allowed");
        assert_eq!(refusal("/a/é"), "only letters, digits, . _ - are allowed");
    }

    #[tokio::test]
    async fn a_path_under_an_unknown_mount_is_outside() {
        let vfs = Vfs::new(vec![point("a", Access::ReadWrite, Arc::default())]);
        assert!(matches!(
            vfs.read("/etc/passwd").await,
            Err(FsError::NoSuchMount)
        ));
    }

    #[tokio::test]
    async fn a_read_only_mount_refuses_writes_before_its_mount_sees_them() {
        let mount = Arc::new(Memory::default());
        let vfs = Vfs::new(vec![point("ro", Access::ReadOnly, mount.clone())]);
        assert!(matches!(
            vfs.write("/ro/x", Bytes::from_static(b"x")).await,
            Err(FsError::ReadOnly("ro"))
        ));
        assert!(matches!(
            vfs.remove("/ro/x").await,
            Err(FsError::ReadOnly(_))
        ));
        assert_eq!(mount.writes.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_directory_lists_only_what_is_under_it() {
        let vfs = Vfs::new(vec![point("a", Access::ReadWrite, Arc::default())]);
        for path in ["/a/dir/x", "/a/dir2/x", "/a/top"] {
            vfs.write(path, Bytes::from_static(b"1")).await.unwrap();
        }
        let listed: Vec<String> = vfs
            .list("/a/dir")
            .await
            .unwrap()
            .into_iter()
            .map(|entry| entry.path)
            .collect();
        assert_eq!(listed, ["/a/dir/x"]);
        assert_eq!(vfs.list("/a").await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn copy_crosses_mounts() {
        let vfs = Vfs::new(vec![
            point("a", Access::ReadWrite, Arc::default()),
            point("b", Access::ReadWrite, Arc::default()),
        ]);
        vfs.write("/a/note.md", Bytes::from_static(b"hello"))
            .await
            .unwrap();
        let copied = vfs.copy("/a/note.md", "/b/kept/note.md").await.unwrap();
        assert_eq!(copied.path, "/b/kept/note.md");
        assert_eq!(copied.size_bytes, 5);
        assert_eq!(
            vfs.read("/b/kept/note.md").await.unwrap(),
            Bytes::from_static(b"hello")
        );
    }

    #[tokio::test]
    async fn a_file_needs_a_path_under_its_mount() {
        let vfs = Vfs::new(vec![point("a", Access::ReadWrite, Arc::default())]);
        assert!(matches!(
            vfs.write("/a", Bytes::new()).await,
            Err(FsError::InvalidPath("a file path is needed"))
        ));
        assert!(matches!(
            vfs.read("/a/missing").await,
            Err(FsError::NotFound)
        ));
    }

    /// A mount holding one file of 9 MiB, which it never reads.
    struct Large;

    impl Mount for Large {
        fn stat<'a>(&'a self, rel: &'a str) -> FsFuture<'a, Option<FileMeta>> {
            Box::pin(async move {
                Ok(Some(FileMeta {
                    rel: rel.to_owned(),
                    size_bytes: 9 * 1024 * 1024,
                    modified: AT,
                }))
            })
        }

        fn list<'a>(&'a self, _: &'a str, _: u32) -> FsFuture<'a, Vec<FileMeta>> {
            Box::pin(async move { Ok(Vec::new()) })
        }

        fn read<'a>(&'a self, _: &'a str) -> FsFuture<'a, Option<Bytes>> {
            unreachable!("a large file is never read")
        }

        fn write<'a>(&'a self, _: &'a str, _: Bytes) -> FsFuture<'a, FileMeta> {
            unreachable!("nothing is written")
        }

        fn remove<'a>(&'a self, _: &'a str) -> FsFuture<'a, bool> {
            Box::pin(async move { Ok(false) })
        }
    }

    #[tokio::test]
    async fn a_large_file_is_refused_without_reading_it() {
        let vfs = Vfs::new(vec![
            MountPoint {
                name: "big",
                description: "One large file.",
                access: Access::ReadWrite,
                mount: Arc::new(Large),
            },
            point("a", Access::ReadWrite, Arc::default()),
        ]);
        assert!(matches!(
            vfs.read("/big/film.m2ts").await,
            Err(FsError::TooLarge)
        ));
        assert!(matches!(
            vfs.copy("/big/film.m2ts", "/a/film.m2ts").await,
            Err(FsError::TooLarge)
        ));
    }

    #[test]
    fn safe_names_are_one_segment() {
        assert_eq!(safe_name("../My résumé.pdf"), "_My_r_sum_.pdf");
        assert_eq!(safe_name("..."), "file");
        assert_eq!(safe_name("report-2026_v1.txt"), "report-2026_v1.txt");
        assert_eq!(safe_name(&"a".repeat(150)).len(), 100);
    }
}
