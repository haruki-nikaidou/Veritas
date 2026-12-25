//! Object keys: the names a service gives its objects within its scope.

/// The longest key, in bytes (the table's `object_key_length`).
const MAX_KEY_BYTES: usize = 512;

/// Whether `byte` may appear in a key segment.
const fn is_key_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-')
}

/// Whether `key` is an object key: 1 to 512 bytes of `/`-separated
/// segments, each non-empty, made only of `A-Z a-z 0-9 . _ -`, and neither
/// `.` nor `..`.
pub fn is_object_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= MAX_KEY_BYTES
        && key.split('/').all(|segment| {
            !segment.is_empty()
                && segment != "."
                && segment != ".."
                && segment.bytes().all(is_key_byte)
        })
}

/// Whether `prefix` can start a key: at most 512 bytes of
/// `A-Z a-z 0-9 . _ - /`, empty included. It is a plain string prefix, not
/// a path.
pub fn is_key_prefix(prefix: &str) -> bool {
    prefix.len() <= MAX_KEY_BYTES && prefix.bytes().all(|byte| is_key_byte(byte) || byte == b'/')
}

/// Whether `prefix` names a directory: empty, or an object key followed by
/// `/`.
pub fn is_directory_prefix(prefix: &str) -> bool {
    prefix.is_empty() || prefix.strip_suffix('/').is_some_and(is_object_key)
}

/// A key [`is_object_key`] accepts.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ObjectKey(String);

impl ObjectKey {
    /// `key`, or `InvalidInput` unless it is an object key.
    pub fn parse(key: impl Into<String>) -> Result<Self, base::Error> {
        let key = key.into();
        if is_object_key(&key) {
            Ok(Self(key))
        } else {
            Err(base::Error::InvalidInput)
        }
    }

    /// A key read back from `service_storage.object`, which only ever holds
    /// parsed keys.
    pub(crate) const fn trusted(key: String) -> Self {
        Self(key)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_segments_of_safe_characters() {
        for key in ["a", "videos/1/index.m3u8", "a_b-c.d", &"a".repeat(512)] {
            assert!(is_object_key(key), "{key:?}");
        }
        for key in [
            "",
            "/a",
            "a/",
            "a//b",
            "a/../b",
            ".",
            "a b",
            "a%b",
            "é",
            &"a".repeat(513),
        ] {
            assert!(!is_object_key(key), "{key:?}");
        }
    }

    #[test]
    fn prefixes_are_any_start_of_a_key() {
        for prefix in ["", "videos/", "videos/1/seg_"] {
            assert!(is_key_prefix(prefix), "{prefix:?}");
        }
        assert!(!is_key_prefix("a b"));
    }

    #[test]
    fn a_directory_prefix_is_empty_or_a_key_and_a_slash() {
        for prefix in ["", "a/", "a/b/"] {
            assert!(is_directory_prefix(prefix), "{prefix:?}");
        }
        for prefix in ["a", "/", "a//", "../", "a b/"] {
            assert!(!is_directory_prefix(prefix), "{prefix:?}");
        }
    }
}
