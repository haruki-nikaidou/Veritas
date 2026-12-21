//! Scopes: the areas services keep their files in.

/// A service's own area in every member's storage. A module declares one unit
/// type per area; `NAME` starts with the module's name and never changes once
/// objects exist.
pub trait Scope: Send + Sync + 'static {
    /// 1 to 32 of `a-z`, `0-9` and `_`, starting with a letter.
    const NAME: &'static str;
}

/// The files of one home-agent conversation: `<session id>/…`. Kept here,
/// not in `home_agent`, because a module an agent hands such a file to
/// grants itself access to it ([`Grant::File`](crate::services::grant::Grant)).
pub struct SessionFiles;

impl Scope for SessionFiles {
    const NAME: &'static str = "home_agent_session";
}

/// The home agent's lasting files for a member.
pub struct HomeFiles;

impl Scope for HomeFiles {
    const NAME: &'static str = "home_agent_home";
}

/// Whether `name` is a scope name (the table's `object_scope_format`).
pub const fn is_scope_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty() || bytes.len() > 32 || !bytes[0].is_ascii_lowercase() {
        return false;
    }
    let mut index = 1;
    while index < bytes.len() {
        let byte = bytes[index];
        if !(byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_') {
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_names_are_short_lowercase_words() {
        for name in ["ai_agent", "a", &"a".repeat(32)] {
            assert!(is_scope_name(name), "{name:?}");
        }
        for name in ["", "Ai", "1a", "a-b", &"a".repeat(33)] {
            assert!(!is_scope_name(name), "{name:?}");
        }
    }
}
