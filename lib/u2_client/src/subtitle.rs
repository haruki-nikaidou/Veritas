use crate::Error;
use crate::page::{self, SearchPage, count, first, parameter, selector, size, text, time};
use scraper::{ElementRef, Selector};
use serde_json::Value;
use std::fmt;
use std::sync::LazyLock;
use time::PrimitiveDateTime;
use url::Url;

/// The number U2 knows a subtitle by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SubtitleId(pub u32);

impl fmt::Display for SubtitleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// The number of a language, as the search form for subtitles has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Language(pub u8);

impl Language {
    pub const BULGARIAN: Self = Self(1);
    pub const CROATIAN: Self = Self(2);
    pub const CZECH: Self = Self(3);
    pub const DANISH: Self = Self(4);
    pub const DUTCH: Self = Self(5);
    pub const ENGLISH: Self = Self(6);
    pub const ESTONIAN: Self = Self(7);
    pub const FINNISH: Self = Self(8);
    pub const FRENCH: Self = Self(9);
    pub const GERMAN: Self = Self(10);
    pub const GREEK: Self = Self(11);
    pub const HEBREW: Self = Self(12);
    pub const HUNGARIAN: Self = Self(13);
    pub const ITALIAN: Self = Self(14);
    pub const JAPANESE: Self = Self(15);
    pub const KOREAN: Self = Self(16);
    pub const NORWEGIAN: Self = Self(17);
    pub const OTHER: Self = Self(18);
    pub const POLISH: Self = Self(19);
    pub const PORTUGUESE: Self = Self(20);
    pub const ROMANIAN: Self = Self(21);
    pub const RUSSIAN: Self = Self(22);
    pub const SERBIAN: Self = Self(23);
    pub const SLOVAK: Self = Self(24);
    /// 简体中文.
    pub const SIMPLIFIED_CHINESE: Self = Self(25);
    pub const SPANISH: Self = Self(26);
    pub const SWEDISH: Self = Self(27);
    /// 繁體中文.
    pub const TRADITIONAL_CHINESE: Self = Self(28);
    pub const TURKISH: Self = Self(29);
    pub const SLOVENIAN: Self = Self(30);
    pub const THAI: Self = Self(31);
    /// 正體中文, which U2 keeps apart from [`Self::TRADITIONAL_CHINESE`].
    pub const TRADITIONAL_CHINESE_TAIWAN: Self = Self(32);
}

/// A search for subtitles. The default one lists every subtitle.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubtitleSearch {
    pub keywords: String,
    /// Only subtitles in this language.
    pub language: Option<Language>,
    /// The first page is 0.
    pub page: u32,
}

impl SubtitleSearch {
    /// Subtitles in any language with `keywords` in the title.
    pub fn new(keywords: impl Into<String>) -> Self {
        Self {
            keywords: keywords.into(),
            ..Self::default()
        }
    }

    /// The address the search form of `base` leads to.
    pub(crate) fn url(&self, base: &Url) -> Result<Url, Error> {
        let mut url = base.join("subtitles.php")?;
        let language = self.language.map_or(0, |Language(id)| id);
        let mut query = url.query_pairs_mut();
        query
            .append_pair("search", &self.keywords)
            .append_pair("lang_id", &language.to_string());
        if self.page > 0 {
            query.append_pair("page", &self.page.to_string());
        }
        drop(query);
        Ok(url)
    }
}

/// Who uploaded a subtitle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Uploader {
    Member {
        id: u32,
        name: String,
    },
    /// The account is gone; only its number is left.
    Deleted {
        id: u32,
    },
    Anonymous,
}

/// A subtitle as a search lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subtitle {
    pub id: SubtitleId,
    pub title: String,
    /// As U2 names it, e.g. `S.Chinese(简体中文)`.
    pub language: String,
    /// In the member's time zone.
    pub uploaded_at: PrimitiveDateTime,
    /// In bytes, as exact as the three decimals U2 shows.
    pub size: u64,
    /// How often it was downloaded.
    pub hits: u32,
    pub uploader: Uploader,
}

static FORM: LazyLock<Selector> =
    LazyLock::new(|| selector(r#"form[action*="subtitles.php"] select[name="lang_id"]"#));
/// The rows' table has no class; what a title does when clicked tells them.
static TITLE: LazyLock<Selector> =
    LazyLock::new(|| selector(r#"tr > td > a[onclick*="show_detail("]"#));
static LANGUAGE: LazyLock<Selector> = LazyLock::new(|| selector("img[title]"));
static MEMBER: LazyLock<Selector> = LazyLock::new(|| selector(r#"a[href*="userdetails.php?id="]"#));
static DELETED: LazyLock<Selector> = LazyLock::new(|| selector("s"));

/// The subtitles on the page `body`. A search that found nothing has the
/// search form and no rows.
pub fn parse(body: &str) -> Result<SearchPage<Subtitle>, Error> {
    let page = page::read(body)?;
    if page.select(&FORM).next().is_none() {
        return Err(Error::Page("search form for subtitles"));
    }
    let mut subtitles = Vec::new();
    for title in page.select(&TITLE) {
        subtitles.push(subtitle(title)?);
    }
    page::search_page(subtitles, body)
}

/// The subtitle in whose row `title` is.
fn subtitle(title: ElementRef<'_>) -> Result<Subtitle, Error> {
    let cells: Vec<_> = title
        .ancestors()
        .filter_map(ElementRef::wrap)
        .find(|ancestor| ancestor.value().name() == "tr")
        .map(|row| row.child_elements().collect())
        .unwrap_or_default();
    let [language, _, uploaded_at, length, hits, uploader, ..] = cells[..] else {
        return Err(Error::Page("row of a subtitle"));
    };
    Ok(Subtitle {
        id: title
            .attr("onclick")
            .and_then(|script| script.split_once("show_detail(")?.1.split_once(')'))
            .and_then(|(id, _)| id.trim().parse().ok())
            .map(SubtitleId)
            .ok_or(Error::Page("ID of a subtitle"))?,
        title: text(title),
        language: first(language, &LANGUAGE)
            .and_then(|flag| flag.attr("title"))
            .ok_or(Error::Page("language of a subtitle"))?
            .to_owned(),
        uploaded_at: time(uploaded_at).ok_or(Error::Page("upload time of a subtitle"))?,
        size: size(length).ok_or(Error::Page("size of a subtitle"))?,
        hits: count(hits).ok_or(Error::Page("hits of a subtitle"))?,
        uploader: self::uploader(uploader).ok_or(Error::Page("uploader of a subtitle"))?,
    })
}

fn uploader(cell: ElementRef<'_>) -> Option<Uploader> {
    if let Some(member) = first(cell, &MEMBER) {
        return Some(Uploader::Member {
            id: parameter(member.attr("href")?, "id")?,
            name: text(member),
        });
    }
    match first(cell, &DELETED) {
        Some(id) => Some(Uploader::Deleted {
            id: text(id).parse().ok()?,
        }),
        None => Some(Uploader::Anonymous),
    }
}

/// Where the page of subtitles asks for the details of subtitle `id`, which
/// its rows leave out.
pub fn details_url(id: SubtitleId, base: &Url) -> Result<Url, Error> {
    let mut url = base.join("subtitles.php")?;
    url.query_pairs_mut()
        .append_pair("ajax", "3")
        .append_pair("id", &id.to_string());
    Ok(url)
}

/// The download link of subtitle `id`, made of its details `body` as the
/// page's script `show_detail` makes it.
pub fn parse_link(body: &str, id: SubtitleId, base: &Url) -> Result<Url, Error> {
    const UNREADABLE: Error = Error::Page("details of a subtitle");
    let details: Value = serde_json::from_str(body).map_err(|_| UNREADABLE)?;
    if let Some(message) = details["error"].as_str().filter(|error| !error.is_empty()) {
        return Err(Error::Refused(message.to_owned()));
    }
    // PHP writes a number from the database as either. It is 0 for a
    // subtitle that was uploaded for no torrent.
    let torrent = match &details["torrent_id"] {
        Value::Number(torrent) => torrent.as_u64(),
        Value::String(torrent) => torrent.parse().ok(),
        _ => None,
    }
    .ok_or(UNREADABLE)?;
    let mut url = base.join("downloadsubs.php")?;
    url.query_pairs_mut()
        .append_pair("torrentid", &torrent.to_string())
        .append_pair("subid", &id.to_string());
    Ok(url)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use time::macros::datetime;

    const PAGE: &str = include_str!("../tests/fixtures/subtitles.html");

    #[test]
    fn the_address_is_the_one_the_form_leads_to() {
        let base = Url::parse("https://u2.dmhy.org/").unwrap();
        assert_eq!(
            SubtitleSearch::new("CLANNAD").url(&base).unwrap().as_str(),
            "https://u2.dmhy.org/subtitles.php?search=CLANNAD&lang_id=0"
        );
        let search = SubtitleSearch {
            language: Some(Language::SIMPLIFIED_CHINESE),
            page: 1,
            ..SubtitleSearch::new("a&b c")
        };
        assert_eq!(
            search.url(&base).unwrap().as_str(),
            "https://u2.dmhy.org/subtitles.php?search=a%26b+c&lang_id=25&page=1"
        );
    }

    #[test]
    fn every_subtitle_of_a_page_is_read() {
        let found = parse(PAGE).unwrap();
        assert_eq!(found.last_page, 0);
        assert_eq!(
            found.items[0],
            Subtitle {
                id: SubtitleId(5473),
                title: "[CLANNAD -クラナド-][BDrip][01-24+SP Fin][ASS][Sumisora简繁]\
                    [文件名对应mawen1250版][完美匹配]"
                    .to_owned(),
                language: "S.Chinese(简体中文)".to_owned(),
                uploaded_at: datetime!(2013-12-27 15:51:50),
                size: 544_812,
                hits: 586,
                uploader: Uploader::Deleted { id: 39159 },
            }
        );
        let uploaders: Vec<_> = found.items[1..]
            .iter()
            .map(|subtitle| subtitle.uploader.clone())
            .collect();
        assert_eq!(
            uploaders,
            [
                Uploader::Anonymous,
                Uploader::Member {
                    id: 1001,
                    name: "member".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn nothing_found_differs_from_another_page() {
        let nothing = parse(&PAGE.replace("show_detail(", "")).unwrap();
        assert!(nothing.items.is_empty());

        let details = include_str!("../tests/fixtures/details.html");
        assert!(matches!(parse(details), Err(Error::Page(_))));
    }

    #[test]
    fn the_download_link_is_made_of_the_details() {
        let base = Url::parse("https://u2.dmhy.org/").unwrap();
        let link = |body: &str| parse_link(body, SubtitleId(5473), &base);
        for (torrent, number) in [("\"6039\"", 6039), ("6039", 6039), ("0", 0)] {
            let body = format!(r#"{{"title":"a","torrent_id":{torrent},"torrents":null}}"#);
            assert_eq!(
                link(&body).unwrap().as_str(),
                format!("https://u2.dmhy.org/downloadsubs.php?torrentid={number}&subid=5473")
            );
        }
        let refused = link(r#"{"error":"no such subtitle"}"#);
        assert!(matches!(refused, Err(Error::Refused(message)) if message == "no such subtitle"));
        for body in ["null", "{}", "<html></html>"] {
            assert!(matches!(link(body), Err(Error::Page(_))), "{body}");
        }
    }
}
