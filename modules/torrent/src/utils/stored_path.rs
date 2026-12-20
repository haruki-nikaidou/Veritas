//! Where a torrent's file is stored: its path in the torrent, made a legal
//! object key. A segment that is one already is kept; any other is cleaned
//! and given a hash of its original bytes, so two names cleaned alike stay
//! apart, and the same name always lands on the same path.

/// The longest segment this produces from a name that needed cleaning.
const MAX_SEGMENT_BYTES: usize = 100;
/// The longest extension kept apart from the stem.
const MAX_EXTENSION_BYTES: usize = 16;

/// Whether `byte` may appear in an object key segment.
const fn is_key_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')
}

/// FNV-1a, 32 bits: stable across Rust versions, unlike std's hashers.
fn fnv1a(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in bytes {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

/// The storable form of one path segment: unchanged when it is already a
/// legal object key segment not starting with `.`.
pub fn stored_segment(segment: &str) -> String {
    if !segment.starts_with('.') && !segment.is_empty() && segment.bytes().all(is_key_byte) {
        return segment.to_owned();
    }
    let hash = format!("{:08x}", fnv1a(segment.as_bytes()));
    let cleaned: String = segment
        .chars()
        .map(|c| {
            if c.is_ascii() && is_key_byte(c as u8) {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim_start_matches('.')
        .to_owned();
    // Every char is ASCII now: any byte index is a char boundary.
    let (stem, extension) = match cleaned.rsplit_once('.') {
        Some((stem, extension))
            if !stem.is_empty()
                && !extension.is_empty()
                && extension.len() <= MAX_EXTENSION_BYTES =>
        {
            (stem, Some(extension))
        }
        _ => (cleaned.as_str(), None),
    };
    // `-` and the hash, then `.` and the extension.
    let fixed = hash
        .len()
        .saturating_add(1)
        .saturating_add(extension.map_or(0, |extension| extension.len().saturating_add(1)));
    let stem = stem
        .get(..MAX_SEGMENT_BYTES.saturating_sub(fixed).min(stem.len()))
        .unwrap_or_default();
    match extension {
        Some(extension) => format!("{stem}-{hash}.{extension}"),
        None => format!("{stem}-{hash}"),
    }
}

/// The storable relative path of a torrent file's name (`/`-separated, as
/// qBittorrent reports it); `None` when it has an empty, `.` or `..`
/// segment.
pub fn stored_path(name: &str) -> Option<String> {
    let mut segments = Vec::new();
    for segment in name.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return None;
        }
        segments.push(stored_segment(segment));
    }
    Some(segments.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_object_key(key: &str) -> bool {
        key.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment.bytes().all(is_key_byte)
        })
    }

    #[test]
    fn a_legal_path_is_kept() {
        assert_eq!(
            stored_path("BDMV/STREAM/00002.m2ts").as_deref(),
            Some("BDMV/STREAM/00002.m2ts")
        );
    }

    #[test]
    fn other_names_are_cleaned_apart_and_alike_every_time() {
        let film = stored_path("映画/本編 01.mkv").unwrap();
        let other = stored_path("動画/本編 02.mkv").unwrap();
        assert!(is_object_key(&film), "{film}");
        let (folder, file) = film.split_once('/').unwrap();
        let (other_folder, other_file) = other.split_once('/').unwrap();
        assert_ne!(folder, other_folder);
        assert_ne!(file, other_file);
        assert!(
            file.ends_with(".mkv") && file.starts_with("___01-"),
            "{file}"
        );
        assert_eq!(stored_path("映画/本編 01.mkv").unwrap(), film);
    }

    #[test]
    fn a_hidden_name_loses_its_dot() {
        let hidden = stored_segment(".nfo");
        assert!(
            !hidden.starts_with('.') && is_object_key(&hidden),
            "{hidden}"
        );
    }

    #[test]
    fn a_long_name_is_cut_to_the_limit() {
        let long = format!("{}.mkv", "長".repeat(200));
        let stored = stored_segment(&long);
        assert!(
            stored.len() <= MAX_SEGMENT_BYTES && stored.ends_with(".mkv"),
            "{stored}"
        );
    }

    #[test]
    fn a_path_leaving_the_torrent_is_refused() {
        assert_eq!(stored_path("../x"), None);
        assert_eq!(stored_path("a//b"), None);
        assert_eq!(stored_path("a/./b"), None);
    }
}
