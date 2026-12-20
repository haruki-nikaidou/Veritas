//! `SKILL.md`: a skill's name, description and state in front matter, then
//! its instructions.
//!
//! ```text
//! ---
//! name: weekly-report
//! description: Use when the member asks for the weekly spending report.
//! enabled: false
//! ---
//! <body>
//! ```

/// A skill as its `SKILL.md` holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillFile {
    pub name: String,
    pub description: String,
    /// `false`: the agent is not shown it.
    pub enabled: bool,
    /// The instructions, Markdown.
    pub body: String,
}

/// The skill in `text`; `None` when it does not start with front matter
/// that is closed and names both `name` and `description`. Values are
/// trimmed and lose one pair of surrounding quotes; unknown keys are
/// ignored; `enabled` is `false` only for the value `false`.
pub fn parse(text: &str) -> Option<SkillFile> {
    let rest = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))?;
    let mut name = None;
    let mut description = None;
    let mut enabled = true;
    let mut offset: usize = 0;
    let mut closed = false;
    for line in rest.split_inclusive('\n') {
        offset = offset.saturating_add(line.len());
        let line = line.trim_end_matches(['\n', '\r']);
        if line.trim_end() == "---" {
            closed = true;
            break;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = unquote(value.trim()).to_owned();
        match key.trim() {
            "name" => name = Some(value),
            "description" => description = Some(value),
            "enabled" => enabled = value != "false",
            _ => {}
        }
    }
    if !closed {
        return None;
    }
    Some(SkillFile {
        name: name?,
        description: description?,
        enabled,
        body: rest[offset..].trim_start_matches(['\n', '\r']).to_owned(),
    })
}

/// `value` without one pair of surrounding `"` or `'`.
fn unquote(value: &str) -> &str {
    for quote in ['"', '\''] {
        if let Some(inner) = value
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote))
        {
            return inner;
        }
    }
    value
}

/// `skill` as `SKILL.md`: the description on one line, `enabled` written
/// only when it is `false`.
pub fn render(skill: &SkillFile) -> String {
    let description = skill.description.replace(['\r', '\n'], " ");
    let enabled = if skill.enabled {
        ""
    } else {
        "enabled: false\n"
    };
    format!(
        "---\nname: {}\ndescription: {description}\n{enabled}---\n{}",
        skill.name, skill.body
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rendered_skill_parses_back() {
        for enabled in [true, false] {
            let skill = SkillFile {
                name: "weekly-report".into(),
                description: "Use when the member asks for the weekly report.".into(),
                enabled,
                body: "# Steps\n\n1. List the week's transactions.\n".into(),
            };
            assert_eq!(parse(&render(&skill)), Some(skill));
        }
    }

    #[test]
    fn text_without_closed_front_matter_is_no_skill() {
        assert_eq!(parse("# Just Markdown\n"), None);
        assert_eq!(parse("---\nname: a\ndescription: b\n"), None);
        assert_eq!(parse("---\nname: a\n---\nbody"), None);
    }

    #[test]
    fn quoted_values_lose_their_quotes() {
        let skill = parse(
            "---\nname: 'tidy-downloads'\ndescription: \"Sort: by date\"\nauthor: x\n---\n\nBody",
        )
        .unwrap();
        assert_eq!(skill.name, "tidy-downloads");
        assert_eq!(skill.description, "Sort: by date");
        assert!(skill.enabled);
        assert_eq!(skill.body, "Body");
    }
}
