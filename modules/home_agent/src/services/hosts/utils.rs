//! `utils`: pure work on data a script already has, quick enough to do
//! without queueing a task.
//!
//! What needs a permission is a toolset's operation, and what takes long is
//! a task; neither belongs here.

use agent_fs::safe_name;
use automation_script::{Class, Function, HostError, Namespace, Unpacked};
use std::collections::HashSet;
use subtitle::{AssSubtitle, WebVttSubtitle};

/// The most entries of an archive.
const MAX_ENTRIES: usize = 1000;
/// The most an archive's files may take together, in bytes.
const MAX_UNPACKED_BYTES: usize = 64 * 1024 * 1024;
/// The most of [`Unpacked::save_as`] its directories may take, in bytes:
/// with a name, and a directory of the script's before it, it stays well
/// within [`agent_fs::MAX_PATH_BYTES`].
const MAX_DIRECTORY_BYTES: usize = 150;
/// The longest end of a name, after its last dot, that is an extension.
const MAX_EXTENSION_BYTES: usize = 10;

/// The namespace `utils`.
pub fn utils() -> Namespace {
    Namespace::new(
        "utils",
        "Quick work on data the script has, without a task. The instances are plain data: edit \
         their fields with JavaScript, then `toString()`.",
    )
    .class(
        Class::new(
            "AssSubtitle",
            "An ASS subtitle file (`[V4+ Styles]`), UTF-8 or UTF-16.",
            AssSubtitle::parse,
            AssSubtitle::write,
        )
        .function(Function::new(
            "parseText",
            "An event's `text` taken apart: text, line breaks, hard spaces, override tags and \
             drawings. Comments in braces are left out.",
            "text",
            |text: String| Ok(AssSubtitle::parse_text(&text)),
        )),
    )
    .class(Class::new(
        "WebVttSubtitle",
        "A WebVTT subtitle file.",
        WebVttSubtitle::parse,
        WebVttSubtitle::write,
    ))
    .function(Function::unpack(
        "unpack",
        "The files in a ZIP or 7z archive, without its directories and links: at most 1000 \
         entries and 64 MiB unpacked. Throws for an encrypted archive.",
        "archive",
        unpack,
    ))
}

fn unpack(archive: &[u8], room: usize) -> Result<Vec<Unpacked>, HostError> {
    let limits = archive::Limits {
        max_entries: MAX_ENTRIES,
        max_bytes: MAX_UNPACKED_BYTES.min(room),
    };
    let files =
        archive::unpack(archive, limits).map_err(|error| HostError::new(error.to_string()))?;
    let mut taken = HashSet::new();
    Ok(files
        .into_iter()
        .map(|archive::File { path, data }| Unpacked {
            save_as: save_as(&path, &mut taken),
            path,
            data,
        })
        .collect())
}

/// `path` with only what a VFD's path may have, and unlike any in `taken`,
/// which it joins. The extension stays, as it says what the file is.
fn save_as(path: &str, taken: &mut HashSet<String>) -> String {
    let (directories, name) = path.rsplit_once('/').unwrap_or(("", path));
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, extension))
            if !stem.is_empty() && (1..=MAX_EXTENSION_BYTES).contains(&extension.len()) =>
        {
            (stem, format!(".{}", safe_name(extension)))
        }
        _ => (name, String::new()),
    };
    let mut start = String::new();
    for directory in directories.split('/').filter(|name| !name.is_empty()) {
        start.push_str(&safe_name(directory));
        start.push('/');
    }
    if start.len() > MAX_DIRECTORY_BYTES {
        start.clear();
    }
    start.push_str(&safe_name(stem));
    let mut saved = format!("{start}{extension}");
    let mut number = 2_usize;
    while taken.contains(&saved) {
        saved = format!("{start}-{number}{extension}");
        number = number.saturating_add(1);
    }
    taken.insert(saved.clone());
    saved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_is_saved_under_a_path_of_its_own_that_a_vfd_takes() {
        let long = "字".repeat(200);
        let paths = [
            "subs/a.ass".to_owned(),
            "[Group] 第1話/上.ass".to_owned(),
            "[Group] 第1話/下.ass".to_owned(),
            "[Group] 第1話/_-2.ass".to_owned(),
            "README".to_owned(),
            ".hidden".to_owned(),
            "ends with a dot.".to_owned(),
            format!("{long}/{long}.ass"),
            format!("{long}/{long}/b.ass"),
        ];
        let mut taken = HashSet::new();
        let saved: Vec<String> = paths.iter().map(|path| save_as(path, &mut taken)).collect();
        assert_eq!(
            saved[..7],
            [
                "subs/a.ass",
                "_Group___1_/_.ass",
                "_Group___1_/_-2.ass",
                "_Group___1_/_-2-2.ass",
                "README",
                "hidden",
                "ends_with_a_dot.",
            ]
        );
        assert!(saved[7].ends_with("_.ass"), "{}", saved[7]);
        assert_eq!(saved[8], "b.ass");
        assert_eq!(taken.len(), paths.len());
        for path in saved {
            agent_fs::parse(&format!("/session/out/{path}")).unwrap();
        }
    }
}
