//! A file U2 sends, told apart from a page it sends instead.

use crate::client::Answer;
use crate::{Error, page};
use bytes::Bytes;
use reqwest::header::{CONTENT_DISPOSITION, CONTENT_TYPE};

/// The file of a subtitle: a zip, rar or 7z archive, at most a few MiB.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleFile {
    /// The name U2 gives it, without any directory; `None` when it gives
    /// none. Its extension tells the kind of archive.
    pub name: Option<String>,
    pub content: Bytes,
}

/// The file that is `answer`. U2 answers with a page when it does not send
/// the file: [`Error::NotSignedIn`] for one for guests, [`Error::Page`] for
/// any other.
pub fn parse(answer: Answer) -> Result<SubtitleFile, Error> {
    let is_page = answer
        .headers
        .get(CONTENT_TYPE)
        .is_some_and(|kind| kind.as_bytes().starts_with(b"text/html"));
    if is_page {
        page::read(&answer.text())?;
        return Err(Error::Page("file of a subtitle"));
    }
    Ok(SubtitleFile {
        name: answer
            .headers
            .get(CONTENT_DISPOSITION)
            .and_then(|disposition| file_name(&String::from_utf8_lossy(disposition.as_bytes()))),
        content: answer.body,
    })
}

/// The file name in a `Content-Disposition`. Only its last part is kept, so
/// that saving under it never leaves the directory it is saved in.
fn file_name(disposition: &str) -> Option<String> {
    let (_, name) = disposition.split_once("filename=")?;
    let name = match name.strip_prefix('"') {
        Some(quoted) => quoted.split('"').next()?,
        None => name.split(';').next()?,
    };
    let name = name.rsplit(['/', '\\']).next()?.trim();
    (!matches!(name, "" | "." | "..")).then(|| name.to_owned())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use reqwest::header::{HeaderMap, HeaderValue};

    #[test]
    fn a_file_name_never_leaves_its_directory() {
        for (disposition, name) in [
            (
                r#"attachment; filename="a; b.7z" ; charset=utf-8"#,
                "a; b.7z",
            ),
            ("attachment; filename=a.rar; size=1", "a.rar"),
            (r#"attachment; filename="../../etc/a.zip""#, "a.zip"),
            (r#"attachment; filename="C:\a.zip""#, "a.zip"),
        ] {
            assert_eq!(file_name(disposition).as_deref(), Some(name));
        }
        for disposition in [
            "attachment",
            r#"attachment; filename="""#,
            r#"attachment; filename="a/..""#,
        ] {
            assert_eq!(file_name(disposition), None, "{disposition}");
        }
    }

    #[test]
    fn a_page_is_not_taken_for_the_file() {
        let html = HeaderValue::from_static("text/html; charset=utf-8");
        let page = |body: &'static str| Answer {
            headers: HeaderMap::from_iter([(CONTENT_TYPE, html.clone())]),
            body: Bytes::from_static(body.as_bytes()),
        };
        let member = parse(page(include_str!("../tests/fixtures/details.html")));
        assert!(matches!(member, Err(Error::Page(_))), "{member:?}");
        let guest = parse(page("<html></html>"));
        assert!(matches!(guest, Err(Error::NotSignedIn)), "{guest:?}");
    }

    #[test]
    fn the_content_is_kept_as_it_is() {
        let body = Bytes::from_static(b"7z\xbc\xaf\x27\x1c\x00\r\n");
        let file = parse(Answer {
            headers: HeaderMap::new(),
            body: body.clone(),
        })
        .unwrap();
        assert_eq!(file.name, None);
        assert_eq!(file.content, body);
    }
}
