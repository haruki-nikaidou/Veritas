//! # `agent_fs`: the files an agent may reach
//!
//! An agent names a file by an absolute path, `/<mount>/<path>`, and reaches
//! it only through a [`Vfs`]: the mounts it was handed, each a [`Mount`]
//! some module offers. Nothing outside them can be named, and a path never
//! leaves its mount: its segments are made only of `A-Z a-z 0-9 . _ -` and
//! are never `.` or `..`, so every path also maps to an object key.
//!
//! A directory is a path some file is under, or one made with
//! [`Vfs::make_dir`], which exists with nothing in it. [`Vfs::remove_dir`]
//! deletes one with everything under it.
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
/// The most files or made directories a mount is asked for at once.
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
    #[error("the file is larger than what the script's memory has left")]
    OverMemory,
    #[error("that path is a file")]
    IsFile,
    #[error("the storage limit is reached")]
    NoSpace,
    #[error("file storage is unavailable")]
    Unavailable,
}

/// What a path names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    File(Entry),
    Directory,
}

/// What a directory holds directly at one name, as its mount knows it: a
/// file, a directory, or both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildMeta {
    /// What follows the directory in the paths under it, up to the next
    /// `/`.
    pub name: String,
    /// The file of that name.
    pub file: Option<FileMeta>,
    /// Whether a file is under it, or it was made.
    pub directory: bool,
}

/// What a directory holds directly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Child {
    File(Entry),
    /// By its path.
    Directory(String),
}

/// The future a mount's operation returns.
pub type FsFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, FsError>> + Send + 'a>>;

/// Files under one root, and the directories made there. Every `rel` it is
/// given passed [`parse`].
pub trait Mount: Send + Sync + 'static {
    /// File `rel`, if it exists.
    fn stat<'a>(&'a self, rel: &'a str) -> FsFuture<'a, Option<FileMeta>>;
    /// The files whose `rel` starts with `prefix` (empty, or ending in
    /// `/`) and sorts after `after`, by `rel`, at most `limit`.
    fn list<'a>(
        &'a self,
        prefix: &'a str,
        after: Option<&'a str>,
        limit: u32,
    ) -> FsFuture<'a, Vec<FileMeta>>;
    /// What the directory `prefix` (empty for the mount, else ending in
    /// `/`) holds directly: a [`ChildMeta`] a name, by name, for the names
    /// sorting after `after`; at most `limit`, and fewer only when there
    /// are no more.
    fn children<'a>(
        &'a self,
        prefix: &'a str,
        after: Option<&'a str>,
        limit: u32,
    ) -> FsFuture<'a, Vec<ChildMeta>>;
    /// File `rel`'s content, if it exists.
    fn read<'a>(&'a self, rel: &'a str) -> FsFuture<'a, Option<Bytes>>;
    /// Store `body` as `rel`, replacing a file already there.
    fn write<'a>(&'a self, rel: &'a str, body: Bytes) -> FsFuture<'a, FileMeta>;
    /// Delete file `rel`; whether it existed.
    fn remove<'a>(&'a self, rel: &'a str) -> FsFuture<'a, bool>;
    /// Keep directory `rel` existing, with or without files under it. Out
    /// of sight of [`list`](Self::list) and of anything reading the files.
    fn make_dir<'a>(&'a self, rel: &'a str) -> FsFuture<'a, ()>;
    /// Whether directory `rel` was made, or one under it.
    fn made<'a>(&'a self, rel: &'a str) -> FsFuture<'a, bool>;
    /// Delete every file under directory `rel` (never empty), and what
    /// [`make_dir`](Self::make_dir) keeps existing at or under it; whether
    /// there was any. A file `rel` itself stays.
    fn remove_dir<'a>(&'a self, rel: &'a str) -> FsFuture<'a, bool>;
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
        let mut entries = Vec::new();
        each_file(point.mount.as_ref(), &prefix_of(rel), |meta| {
            entries.push(entry(point.name, meta));
        })
        .await?;
        Ok(entries)
    }

    /// File `path`'s content; [`FsError::NotFound`] when it does not exist,
    /// [`FsError::TooLarge`] over [`MAX_FILE_BYTES`], before reading it.
    pub async fn read(&self, path: &str) -> Result<Bytes, FsError> {
        self.read_within(path, u64::MAX).await
    }

    /// [`read`](Self::read), and [`FsError::OverMemory`], before reading
    /// it, for a file over `max_bytes`.
    pub async fn read_within(&self, path: &str, max_bytes: u64) -> Result<Bytes, FsError> {
        let (point, rel) = self.file(path)?;
        let meta = point.mount.stat(rel).await?.ok_or(FsError::NotFound)?;
        if meta.size_bytes > MAX_FILE_BYTES as u64 {
            return Err(FsError::TooLarge);
        }
        if meta.size_bytes > max_bytes {
            return Err(FsError::OverMemory);
        }
        point.mount.read(rel).await?.ok_or(FsError::NotFound)
    }

    /// `path` as it is always written: without a trailing `/`. It must be
    /// under a mount, and name a file below the mount unless `directory`.
    pub fn canonical(&self, path: &str, directory: bool) -> Result<String, FsError> {
        let (point, rel) = if directory {
            self.resolve(path)?
        } else {
            self.file(path)?
        };
        Ok(if rel.is_empty() {
            format!("/{}", point.name)
        } else {
            format!("/{}/{rel}", point.name)
        })
    }

    /// What `path` names: a file, a directory (a mount, a path some file is
    /// under, or one made), or nothing.
    pub async fn node(&self, path: &str) -> Result<Option<Node>, FsError> {
        let (point, rel) = self.resolve(path)?;
        if rel.is_empty() {
            return Ok(Some(Node::Directory));
        }
        if let Some(meta) = point.mount.stat(rel).await? {
            return Ok(Some(Node::File(entry(point.name, meta))));
        }
        let directory = !point.mount.list(&prefix_of(rel), None, 1).await?.is_empty()
            || point.mount.made(rel).await?;
        Ok(directory.then_some(Node::Directory))
    }

    /// Make directory `path` exist: nothing when it does;
    /// [`FsError::IsFile`] when a file is there.
    pub async fn make_dir(&self, path: &str) -> Result<(), FsError> {
        if self.node(path).await? == Some(Node::Directory) {
            return Ok(());
        }
        let (point, rel) = self.writable(path)?;
        if point.mount.stat(rel).await?.is_some() {
            return Err(FsError::IsFile);
        }
        point.mount.make_dir(rel).await
    }

    /// What directory `path` holds directly, by name: of a name that is
    /// both, the directory, then the file.
    pub async fn children(&self, path: &str) -> Result<Vec<Child>, FsError> {
        let (point, rel) = self.resolve(path)?;
        let prefix = prefix_of(rel);
        let mut children = Vec::new();
        let mut after: Option<String> = None;
        loop {
            let page = point
                .mount
                .children(&prefix, after.as_deref(), MAX_LIST)
                .await?;
            let more = page.len() >= MAX_LIST as usize;
            if more {
                after = page.last().map(|child| child.name.clone());
            }
            for child in page {
                if child.directory {
                    let path = format!("/{}/{prefix}{}", point.name, child.name);
                    children.push(Child::Directory(path));
                }
                if let Some(meta) = child.file {
                    children.push(Child::File(entry(point.name, meta)));
                }
            }
            if !more {
                return Ok(children);
            }
        }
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

    /// Delete directory `path` with every file and directory under it;
    /// whether it existed. A file of the same name stays.
    /// [`FsError::InvalidPath`] for a mount itself.
    pub async fn remove_dir(&self, path: &str) -> Result<bool, FsError> {
        let (point, rel) = self.resolve(path)?;
        if rel.is_empty() {
            return Err(FsError::InvalidPath("a top directory cannot be removed"));
        }
        if point.access == Access::ReadOnly {
            return Err(FsError::ReadOnly(point.name));
        }
        point.mount.remove_dir(rel).await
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

/// The key prefix of what is under `rel`: empty for a mount, else `rel/`.
fn prefix_of(rel: &str) -> String {
    if rel.is_empty() {
        String::new()
    } else {
        format!("{rel}/")
    }
}

/// Gives `see` every file of `mount` under `prefix`, by `rel`: a mount
/// answers at most [`MAX_LIST`] at once, so it is asked until it has no
/// more.
async fn each_file(
    mount: &dyn Mount,
    prefix: &str,
    mut see: impl FnMut(FileMeta),
) -> Result<(), FsError> {
    let mut after: Option<String> = None;
    loop {
        let page = mount.list(prefix, after.as_deref(), MAX_LIST).await?;
        let more = page.len() >= MAX_LIST as usize;
        if more {
            after = page.last().map(|meta| meta.rel.clone());
        }
        page.into_iter().for_each(&mut see);
        if !more {
            return Ok(());
        }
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
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const AT: PrimitiveDateTime = PrimitiveDateTime::MIN;

    /// Files in memory, counting the writes it is asked to do.
    #[derive(Default)]
    struct Memory {
        files: Mutex<BTreeMap<String, Bytes>>,
        dirs: Mutex<BTreeSet<String>>,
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

        fn list<'a>(
            &'a self,
            prefix: &'a str,
            after: Option<&'a str>,
            limit: u32,
        ) -> FsFuture<'a, Vec<FileMeta>> {
            Box::pin(async move {
                Ok(self
                    .files()
                    .iter()
                    .filter(|(rel, _)| rel.starts_with(prefix))
                    .filter(|(rel, _)| after.is_none_or(|after| rel.as_str() > after))
                    .take(limit as usize)
                    .map(|(rel, body)| Self::meta(rel, body))
                    .collect())
            })
        }

        fn children<'a>(
            &'a self,
            prefix: &'a str,
            after: Option<&'a str>,
            limit: u32,
        ) -> FsFuture<'a, Vec<ChildMeta>> {
            Box::pin(async move {
                // By name: its file, and whether it is a directory.
                let mut found: BTreeMap<String, (Option<FileMeta>, bool)> = BTreeMap::new();
                for (rel, body) in self.files().iter() {
                    let Some(rest) = rel.strip_prefix(prefix) else {
                        continue;
                    };
                    match rest.split_once('/') {
                        Some((name, _)) => found.entry(name.to_owned()).or_default().1 = true,
                        None => {
                            found.entry(rest.to_owned()).or_default().0 =
                                Some(Self::meta(rel, body));
                        }
                    }
                }
                for dir in self.dirs.lock().unwrap().iter() {
                    if let Some(rest) = dir.strip_prefix(prefix) {
                        let name = rest.split('/').next().unwrap_or(rest);
                        found.entry(name.to_owned()).or_default().1 = true;
                    }
                }
                Ok(found
                    .into_iter()
                    .filter(|(name, _)| after.is_none_or(|after| name.as_str() > after))
                    .take(limit as usize)
                    .map(|(name, (file, directory))| ChildMeta {
                        name,
                        file,
                        directory,
                    })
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

        fn remove_dir<'a>(&'a self, rel: &'a str) -> FsFuture<'a, bool> {
            Box::pin(async move {
                let under = format!("{rel}/");
                let mut files = self.files();
                let mut dirs = self.dirs.lock().unwrap();
                let had = (files.len(), dirs.len());
                files.retain(|file, _| !file.starts_with(&under));
                dirs.retain(|dir| dir != rel && !dir.starts_with(&under));
                Ok((files.len(), dirs.len()) != had)
            })
        }

        fn make_dir<'a>(&'a self, rel: &'a str) -> FsFuture<'a, ()> {
            Box::pin(async move {
                self.dirs.lock().unwrap().insert(rel.to_owned());
                Ok(())
            })
        }

        fn made<'a>(&'a self, rel: &'a str) -> FsFuture<'a, bool> {
            Box::pin(async move {
                let under = format!("{rel}/");
                Ok(self
                    .dirs
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|dir| dir == rel || dir.starts_with(&under)))
            })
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
        assert!(matches!(
            vfs.remove_dir("/ro/x").await,
            Err(FsError::ReadOnly(_))
        ));
        assert_eq!(mount.writes.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_directory_is_removed_only_below_its_mount() {
        let vfs = Vfs::new(vec![point("a", Access::ReadWrite, Arc::default())]);
        vfs.write("/a/dir/x", Bytes::from_static(b"1"))
            .await
            .unwrap();
        for mount in ["/a", "/a/"] {
            assert!(matches!(
                vfs.remove_dir(mount).await,
                Err(FsError::InvalidPath(_))
            ));
        }
        assert!(vfs.remove_dir("/a/dir/").await.unwrap());
        assert_eq!(vfs.node("/a/dir").await.unwrap(), None);
        assert!(!vfs.remove_dir("/a/dir").await.unwrap());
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

        fn list<'a>(
            &'a self,
            _: &'a str,
            _: Option<&'a str>,
            _: u32,
        ) -> FsFuture<'a, Vec<FileMeta>> {
            Box::pin(async move { Ok(Vec::new()) })
        }

        fn children<'a>(
            &'a self,
            _: &'a str,
            _: Option<&'a str>,
            _: u32,
        ) -> FsFuture<'a, Vec<ChildMeta>> {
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

        fn remove_dir<'a>(&'a self, _: &'a str) -> FsFuture<'a, bool> {
            Box::pin(async move { Ok(false) })
        }

        fn make_dir<'a>(&'a self, _: &'a str) -> FsFuture<'a, ()> {
            unreachable!("nothing is made")
        }

        fn made<'a>(&'a self, _: &'a str) -> FsFuture<'a, bool> {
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
        assert!(matches!(
            vfs.read_within("/a/x", 0).await,
            Err(FsError::NotFound)
        ));
    }

    #[tokio::test]
    async fn a_directory_is_made_or_has_files_under_it() {
        let vfs = Vfs::new(vec![point("a", Access::ReadWrite, Arc::default())]);
        vfs.write("/a/disc/BDMV/index.bdmv", Bytes::from_static(b"1"))
            .await
            .unwrap();
        vfs.write("/a/disc/x.txt", Bytes::from_static(b"12"))
            .await
            .unwrap();
        vfs.make_dir("/a/out").await.unwrap();
        vfs.make_dir("/a/out").await.unwrap();
        vfs.make_dir("/a/disc/empty").await.unwrap();
        assert!(matches!(
            vfs.make_dir("/a/disc/x.txt").await,
            Err(FsError::IsFile)
        ));
        assert_eq!(vfs.node("/a/out").await.unwrap(), Some(Node::Directory));
        assert_eq!(vfs.node("/a/disc").await.unwrap(), Some(Node::Directory));
        assert_eq!(vfs.node("/a").await.unwrap(), Some(Node::Directory));
        assert_eq!(vfs.node("/a/di").await.unwrap(), None);
        assert!(matches!(
            vfs.node("/a/disc/x.txt").await.unwrap(),
            Some(Node::File(Entry { size_bytes: 2, .. }))
        ));
        let children: Vec<(String, bool)> = vfs
            .children("/a/disc")
            .await
            .unwrap()
            .into_iter()
            .map(|child| match child {
                Child::File(file) => (file.path, false),
                Child::Directory(path) => (path, true),
            })
            .collect();
        assert_eq!(
            children,
            [
                ("/a/disc/BDMV".to_owned(), true),
                ("/a/disc/empty".to_owned(), true),
                ("/a/disc/x.txt".to_owned(), false),
            ]
        );
        // Made directories are no files.
        assert_eq!(vfs.list("/a").await.unwrap().len(), 2);
        assert!(matches!(
            vfs.read_within("/a/disc/x.txt", 1).await,
            Err(FsError::OverMemory)
        ));
    }

    #[tokio::test]
    async fn a_listing_goes_on_past_what_a_mount_answers_at_once() {
        let mount = Arc::new(Memory::default());
        for n in 0..MAX_LIST {
            mount
                .files()
                .insert(format!("disc/{n:04}.clpi"), Bytes::new());
            mount.dirs.lock().unwrap().insert(format!("made-{n:04}"));
        }
        mount
            .files()
            .insert("encode/film.mkv".to_owned(), Bytes::new());
        mount
            .files()
            .insert("out.log".to_owned(), Bytes::from_static(b"12"));
        mount.dirs.lock().unwrap().insert("made/empty".to_owned());
        mount.dirs.lock().unwrap().insert("out".to_owned());
        let vfs = Vfs::new(vec![point("a", Access::ReadWrite, mount)]);

        let listed = vfs.list("/a").await.unwrap();
        assert_eq!(listed.len(), MAX_LIST as usize + 2);
        assert_eq!(listed.last().unwrap().path, "/a/out.log");

        let children = vfs.children("/a").await.unwrap();
        // `disc`, `encode`, `made`, every `made-…`, `out` and `out.log`.
        assert_eq!(children.len(), MAX_LIST as usize + 5);
        for name in ["disc", "encode", "made", "out"] {
            let child = Child::Directory(format!("/a/{name}"));
            assert!(children.contains(&child), "{name}");
        }
        assert!(matches!(
            children.last(),
            Some(Child::File(Entry { path, size_bytes: 2, .. })) if path == "/a/out.log"
        ));
        // Made only as the parent of `made/empty`, which sorts after
        // every `made-…`.
        assert_eq!(vfs.node("/a/made").await.unwrap(), Some(Node::Directory));
    }

    #[test]
    fn safe_names_are_one_segment() {
        assert_eq!(safe_name("../My résumé.pdf"), "_My_r_sum_.pdf");
        assert_eq!(safe_name("..."), "file");
        assert_eq!(safe_name("report-2026_v1.txt"), "report-2026_v1.txt");
        assert_eq!(safe_name(&"a".repeat(150)).len(), 100);
    }
}
