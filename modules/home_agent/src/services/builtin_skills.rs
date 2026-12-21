//! The skills Veritas ships. One is shown beside the member's own only
//! while what it needs is there; a skill of the member's of the same name
//! wins over it.

/// A skill that comes with Veritas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltinSkill {
    pub name: &'static str,
    pub description: &'static str,
    /// The instructions, Markdown.
    pub body: &'static str,
}

/// Encoding a Blu-ray disc in background tasks; shown while a task runner
/// is connected.
pub const ENCODE_BLURAY: BuiltinSkill = BuiltinSkill {
    name: "encode-bluray",
    description: "Encode a Blu-ray disc (a BDMV folder in a torrent) to AV1 with FLAC audio, as background tasks, and add it to the streaming library.",
    body: include_str!("../../skills/encode-bluray.md"),
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::skills::is_skill_name;

    #[test]
    fn the_shipped_skill_fits_a_skill_file() {
        let skill = ENCODE_BLURAY;
        assert!(is_skill_name(skill.name), "{}", skill.name);
        assert!((1..=512).contains(&skill.description.chars().count()));
        assert!((1..=32_000).contains(&skill.body.chars().count()));
    }
}
