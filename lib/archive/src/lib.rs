//! # `archive`: what is in a ZIP or 7z file
//!
//! [`unpack`] answers the files of an archive that came from anywhere, in
//! memory. The archive decides nothing about the program that reads it:
//!
//! - [`Limits`] bound how many entries are looked at and how much is
//!   unpacked, whatever sizes the archive claims;
//! - a path that leads out of the archive refuses the whole archive;
//! - directories and links are left out, so every [`File`] is content.

#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::panic)]
#![warn(clippy::arithmetic_side_effects)]

use sevenz_rust2::{ArchiveEntry, ArchiveReader, Password};
use std::io::{Cursor, Read};
use zip::ZipArchive;
use zip::result::ZipError;

/// How a 7z archive starts.
const SEVEN_Z: &[u8] = b"7z\xbc\xaf\x27\x1c";
/// How a ZIP archive starts: with a file, or, without any, with its end.
const ZIP: [&[u8]; 2] = [b"PK\x03\x04", b"PK\x05\x06"];
/// What a 7z header and a decoder may take besides the content, in KiB.
const SEVEN_Z_OVERHEAD_KB: usize = 8 * 1024;

/// How much [`unpack`] takes on.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Files, directories and links in the archive.
    pub max_entries: usize,
    /// The content of all files together.
    pub max_bytes: usize,
}

/// A file of an archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// Its path in the archive: relative, with `/` between its segments,
    /// none of which is empty, `.` or `..`.
    pub path: String,
    pub data: Vec<u8>,
}

/// Why an archive was not unpacked.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("this is no ZIP or 7z archive, and no other is read")]
    Unknown,
    #[error("the archive is encrypted")]
    Encrypted,
    #[error("the archive has more than {0} entries")]
    TooManyEntries(usize),
    #[error("the archive's files take more than {0} bytes unpacked")]
    TooLarge(usize),
    #[error("unpacking the archive takes too much memory")]
    TooMuchMemory,
    /// A path that is absolute, or has a drive letter, a `..` or no name.
    #[error("the archive has a file with an unsafe path: {0:.100}")]
    UnsafePath(String),
    /// A compression method, or another part of the format.
    #[error("the archive uses what is not supported: {0}")]
    Unsupported(String),
    #[error("the archive is damaged: {0}")]
    Damaged(String),
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        // `zip` tells of an unknown compression method on the first read.
        match error.downcast::<ZipError>() {
            Ok(error) => error.into(),
            Err(error) => Self::Damaged(error.to_string()),
        }
    }
}

impl From<ZipError> for Error {
    fn from(error: ZipError) -> Self {
        match error {
            ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) => Self::Encrypted,
            ZipError::UnsupportedArchive(what) => Self::Unsupported(what.to_owned()),
            ZipError::CompressionMethodNotSupported(method) => {
                Self::Unsupported(format!("ZIP compression method {method}"))
            }
            other => Self::Damaged(other.to_string()),
        }
    }
}

impl From<sevenz_rust2::Error> for Error {
    fn from(error: sevenz_rust2::Error) -> Self {
        use sevenz_rust2::Error as SevenZ;
        match error {
            SevenZ::PasswordRequired => Self::Encrypted,
            // How it names the encryption, which is not built in.
            SevenZ::UnsupportedCompressionMethod(method) if method.starts_with("AES") => {
                Self::Encrypted
            }
            SevenZ::UnsupportedCompressionMethod(method) => Self::Unsupported(method),
            SevenZ::Unsupported(what) => Self::Unsupported(what.into_owned()),
            SevenZ::MaxMemLimited { .. } => Self::TooMuchMemory,
            other => Self::Damaged(other.to_string()),
        }
    }
}

/// The files in `archive`, a ZIP or 7z file by its first bytes.
pub fn unpack(archive: &[u8], limits: Limits) -> Result<Vec<File>, Error> {
    if archive.starts_with(SEVEN_Z) {
        unpack_7z(archive, limits)
    } else if ZIP.iter().any(|start| archive.starts_with(start)) {
        unpack_zip(archive, limits)
    } else {
        Err(Error::Unknown)
    }
}

fn unpack_zip(archive: &[u8], limits: Limits) -> Result<Vec<File>, Error> {
    let mut archive = ZipArchive::new(Cursor::new(archive))?;
    if archive.len() > limits.max_entries {
        return Err(Error::TooManyEntries(limits.max_entries));
    }
    let mut left = limits.max_bytes;
    let mut files = Vec::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        if !entry.is_file() {
            continue;
        }
        // Many writers store UTF-8 without the flag that says so.
        let path = match std::str::from_utf8(entry.name_raw()) {
            Ok(name) => relative(name)?,
            Err(_) => relative(&entry.name()?)?,
        };
        // The size is what the archive claims; what is read counts.
        let claimed = usize::try_from(entry.size()).unwrap_or(usize::MAX);
        let mut data = Vec::with_capacity(claimed.min(left));
        let most = u64::try_from(left).unwrap_or(u64::MAX).saturating_add(1);
        entry.by_ref().take(most).read_to_end(&mut data)?;
        left = left
            .checked_sub(data.len())
            .ok_or(Error::TooLarge(limits.max_bytes))?;
        files.push(File { path, data });
    }
    Ok(files)
}

fn unpack_7z(archive: &[u8], limits: Limits) -> Result<Vec<File>, Error> {
    let memory_kb = (limits.max_bytes / 1024).saturating_add(SEVEN_Z_OVERHEAD_KB);
    let mut reader =
        ArchiveReader::new_with_memory_limit(Cursor::new(archive), Password::empty(), memory_kb)?;
    let header = reader.archive();
    if header.files.len() > limits.max_entries {
        return Err(Error::TooManyEntries(limits.max_entries));
    }
    // A block is decoded whole and to its declared size at most, whether or
    // not files claim all of it.
    let blocks = header.blocks.iter().map(|block| block.get_unpack_size());
    let files = header.files.iter().map(ArchiveEntry::size);
    let max_bytes = u64::try_from(limits.max_bytes).unwrap_or(u64::MAX);
    if blocks.fold(0, u64::saturating_add) > max_bytes
        || files.fold(0, u64::saturating_add) > max_bytes
    {
        return Err(Error::TooLarge(limits.max_bytes));
    }
    // Before anything is decoded, and with an error of our own.
    for entry in header.files.iter().filter(|entry| is_file(entry)) {
        relative(&entry.name)?;
    }
    let mut files = Vec::new();
    reader.for_each_entries(|entry, content| {
        if is_file(entry) {
            let path = relative(&entry.name)
                .map_err(|error| sevenz_rust2::Error::Other(error.to_string().into()))?;
            // Within the limit, as the sum of all sizes is.
            let mut data = Vec::with_capacity(usize::try_from(entry.size).unwrap_or_default());
            content.read_to_end(&mut data)?;
            files.push(File { path, data });
        }
        Ok(true)
    })?;
    Ok(files)
}

/// Whether `entry` is content: no directory, no link and no mark that a
/// file is to be deleted.
fn is_file(entry: &ArchiveEntry) -> bool {
    /// Windows' own mark of a link.
    const REPARSE_POINT: u32 = 0x400;
    /// The upper half holds a Unix mode.
    const HAS_MODE: u32 = 0x8000;
    let attributes = entry.windows_attributes;
    let mode = attributes >> 16;
    let link = entry.has_windows_attributes
        && (attributes & REPARSE_POINT != 0
            || (attributes & HAS_MODE != 0 && mode & 0o170_000 == 0o120_000));
    !entry.is_directory && !entry.is_anti_item && !link
}

/// `name` as [`File::path`] has it; refused when it leads anywhere but into
/// the archive.
fn relative(name: &str) -> Result<String, Error> {
    let refused = || Error::UnsafePath(name.to_owned());
    // Windows writers separate with a backslash.
    let slashed = name.replace('\\', "/");
    let drive = matches!(slashed.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic());
    if drive || slashed.starts_with('/') || slashed.contains('\0') {
        return Err(refused());
    }
    let mut path = String::with_capacity(slashed.len());
    for segment in slashed.split('/') {
        match segment {
            "" | "." => continue,
            ".." => return Err(refused()),
            _ => {}
        }
        if !path.is_empty() {
            path.push('/');
        }
        path.push_str(segment);
    }
    if path.is_empty() {
        return Err(refused());
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sevenz_rust2::ArchiveWriter;
    use std::io::Write;
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    const LIMITS: Limits = Limits {
        max_entries: 10,
        max_bytes: 1024 * 1024,
    };

    fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in files {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    /// `files` in one solid block, as 7-Zip writes them.
    fn seven_z_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
        let (entries, contents) = files
            .iter()
            .map(|(name, data)| (ArchiveEntry::new_file(name), (*data).into()))
            .unzip();
        writer.push_archive_entries(entries, contents).unwrap();
        writer.finish().unwrap().into_inner()
    }

    fn both(files: &[(&str, &[u8])]) -> [Vec<u8>; 2] {
        [zip_of(files), seven_z_of(files)]
    }

    fn file(path: &str, data: &[u8]) -> File {
        File {
            path: path.to_owned(),
            data: data.to_vec(),
        }
    }

    fn refusal(archive: &[u8], limits: Limits) -> String {
        unpack(archive, limits).unwrap_err().to_string()
    }

    #[test]
    fn both_formats_give_paths_and_contents() {
        let long = b"Dialogue: ".repeat(10_000);
        for archive in both(&[
            ("[Group] 第01話/上.ass", &long),
            ("fonts\\a.ttf", &[0, 159, 146, 150]),
            ("./empty.txt", b""),
        ]) {
            let mut files = unpack(&archive, LIMITS).unwrap();
            files.sort_by(|a, b| a.path.cmp(&b.path));
            assert_eq!(
                files,
                [
                    file("[Group] 第01話/上.ass", &long),
                    file("empty.txt", b""),
                    file("fonts/a.ttf", &[0, 159, 146, 150]),
                ]
            );
        }
        assert_eq!(unpack(&zip_of(&[]), LIMITS).unwrap(), []);
    }

    #[test]
    fn directories_and_links_are_left_out() {
        let options = SimpleFileOptions::default();
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer.add_directory("subs", options).unwrap();
        writer
            .add_symlink("subs/link", "/etc/passwd", options)
            .unwrap();
        writer.start_file("subs/a", options).unwrap();
        writer.write_all(b"a").unwrap();
        let archive = writer.finish().unwrap().into_inner();
        assert_eq!(unpack(&archive, LIMITS).unwrap(), [file("subs/a", b"a")]);

        let mut link = ArchiveEntry::new_file("subs/link");
        link.has_windows_attributes = true;
        link.windows_attributes = 0x8000 | (0o120_777 << 16);
        let mut writer = ArchiveWriter::new(Cursor::new(Vec::new())).unwrap();
        writer
            .push_archive_entry::<&[u8]>(ArchiveEntry::new_directory("subs"), None)
            .unwrap();
        writer
            .push_archive_entry(link, Some(b"/etc/passwd".as_slice()))
            .unwrap();
        writer
            .push_archive_entry(ArchiveEntry::new_file("subs/a"), Some(b"a".as_slice()))
            .unwrap();
        let archive = writer.finish().unwrap().into_inner();
        assert_eq!(unpack(&archive, LIMITS).unwrap(), [file("subs/a", b"a")]);
    }

    #[test]
    fn what_is_past_a_limit_is_refused() {
        // Small as an archive, each file within the limit, all of them not.
        let zeros = vec![0; 600];
        for archive in both(&[("a", &zeros), ("b", &zeros)]) {
            let limits = |max_entries, max_bytes| Limits {
                max_entries,
                max_bytes,
            };
            assert_eq!(unpack(&archive, limits(2, 1200)).unwrap().len(), 2);
            assert_eq!(
                refusal(&archive, limits(2, 1199)),
                "the archive's files take more than 1199 bytes unpacked"
            );
            assert_eq!(
                refusal(&archive, limits(1, 1200)),
                "the archive has more than 1 entries"
            );
        }
    }

    #[test]
    fn a_zip_that_claims_a_small_size_is_still_limited() {
        let mut archive = zip_of(&[("a", &[0; 4096])]);
        let size = 4096_u32.to_le_bytes();
        let places: Vec<usize> = (0..archive.len() - 3)
            .filter(|&at| archive[at..at + 4] == size)
            .collect();
        assert!(!places.is_empty());
        for at in places {
            archive[at..at + 4].copy_from_slice(&1_u32.to_le_bytes());
        }
        let limits = Limits {
            max_bytes: 1024,
            ..LIMITS
        };
        assert!(unpack(&archive, limits).is_err());
    }

    #[test]
    fn a_path_out_of_the_archive_refuses_it() {
        for name in [
            "../a",
            "a/../../b",
            "a\\..\\b",
            "/etc/a",
            "\\a",
            "C:\\a",
            ".",
        ] {
            assert!(
                matches!(relative(name), Err(Error::UnsafePath(_))),
                "{name}"
            );
        }
        assert_eq!(relative("a..b/...//c").unwrap(), "a..b/.../c");
        let archive = seven_z_of(&[("ok", b"1"), ("../a", b"2")]);
        assert_eq!(
            refusal(&archive, LIMITS),
            "the archive has a file with an unsafe path: ../a"
        );
    }

    #[test]
    fn an_encrypted_zip_or_one_of_another_method_is_refused() {
        let mut archive = zip_of(&[("a", b"secret")]);
        // The flags of the local header and of the central one: bit 0 is
        // encryption.
        let central = archive
            .windows(4)
            .position(|bytes| bytes == b"PK\x01\x02")
            .unwrap();
        archive[6] |= 1;
        archive[central + 8] |= 1;
        assert_eq!(refusal(&archive, LIMITS), "the archive is encrypted");

        archive[6] &= !1;
        archive[central + 8] &= !1;
        // LZMA, in both headers.
        archive[8] = 14;
        archive[central + 10] = 14;
        assert_eq!(
            refusal(&archive, LIMITS),
            "the archive uses what is not supported: ZIP compression method 14"
        );
    }

    #[test]
    fn a_damaged_or_unknown_file_is_refused() {
        let text = b"some text, long enough to be compressed, compressed, compressed";
        for archive in both(&[("a.txt", text)]) {
            // Any byte changed or the end cut off: an error or what still
            // passes its checksum, and never a panic.
            for at in 0..archive.len() {
                let mut changed = archive.clone();
                changed[at] ^= 0xff;
                if let Ok(files) = unpack(&changed, LIMITS) {
                    assert!(files.iter().all(|file| file.data == text), "byte {at}");
                }
                assert!(unpack(&archive[..at], LIMITS).is_err(), "cut at {at}");
            }
        }
        for unknown in [b"".as_slice(), b"Rar!\x1a\x07\x01\x00", b"plain text"] {
            assert_eq!(
                refusal(unknown, LIMITS),
                "this is no ZIP or 7z archive, and no other is read"
            );
        }
    }
}
