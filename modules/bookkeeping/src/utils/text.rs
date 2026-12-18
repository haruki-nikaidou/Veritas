//! The text rules of names, icons, platforms and currency codes, as the
//! tables check them.

/// `text` trimmed, of `min` to `max` characters; `InvalidInput` otherwise.
pub fn bounded(text: &str, min: usize, max: usize) -> Result<String, base::Error> {
    let text = text.trim();
    let length = text.chars().count();
    if (min..=max).contains(&length) {
        Ok(text.to_owned())
    } else {
        Err(base::Error::InvalidInput)
    }
}

/// Lowercase ASCII letters and digits in groups joined by single `-`.
fn kebab(text: &str) -> bool {
    text.split('-').all(|group| {
        !group.is_empty()
            && group
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    })
}

/// An Iconify icon name, `prefix:name`, at most 64 characters, each side
/// lowercase letters and digits in `-`-joined groups.
pub fn icon(text: &str) -> Result<String, base::Error> {
    let valid = text.len() <= 64
        && text
            .split_once(':')
            .is_some_and(|(prefix, name)| kebab(prefix) && kebab(name));
    if valid {
        Ok(text.to_owned())
    } else {
        Err(base::Error::InvalidInput)
    }
}

/// A key of the web app's platform list: a lowercase letter or digit, then
/// up to 31 of those, `_` or `-`.
pub fn platform(text: &str) -> Result<String, base::Error> {
    let bytes = text.as_bytes();
    let valid = !bytes.is_empty()
        && bytes.len() <= 32
        && bytes.iter().enumerate().all(|(index, &byte)| {
            byte.is_ascii_lowercase()
                || byte.is_ascii_digit()
                || (index > 0 && (byte == b'_' || byte == b'-'))
        });
    if valid {
        Ok(text.to_owned())
    } else {
        Err(base::Error::InvalidInput)
    }
}

/// An ISO 4217 code: three uppercase ASCII letters.
pub fn currency_code(text: &str) -> Result<String, base::Error> {
    if text.len() == 3 && text.bytes().all(|byte| byte.is_ascii_uppercase()) {
        Ok(text.to_owned())
    } else {
        Err(base::Error::InvalidInput)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons() {
        for good in [
            "tabler:home",
            "simple-icons:1password",
            "tabler:device-gamepad-2",
        ] {
            assert!(icon(good).is_ok(), "{good}");
        }
        for bad in [
            "home",
            "tabler:",
            ":home",
            "Tabler:home",
            "tabler:home-",
            "tabler:-home",
            "tabler:home--x",
            "tabler:home:x",
            "tabler:ho me",
            "../x:y",
        ] {
            assert!(icon(bad).is_err(), "{bad}");
        }
        assert!(icon(&format!("tabler:{}", "a".repeat(57))).is_ok());
        assert!(icon(&format!("tabler:{}", "a".repeat(58))).is_err());
    }

    #[test]
    fn platforms_and_codes() {
        assert!(platform("apple_music").is_ok());
        assert!(platform("_x").is_err());
        assert!(platform("Netflix").is_err());
        assert!(currency_code("JPY").is_ok());
        assert!(currency_code("jpy").is_err());
        assert!(currency_code("JPYX").is_err());
    }

    #[test]
    fn bounded_trims_and_counts_characters() {
        assert_eq!(bounded("  家計 ", 1, 2).unwrap(), "家計");
        assert!(bounded("   ", 1, 64).is_err());
        assert_eq!(bounded("", 0, 128).unwrap(), "");
    }
}
