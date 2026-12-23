use crate::Error;
use crate::page::{self, SearchPage, count, first, parameter, selector, size, text, time};
use scraper::{ElementRef, Selector};
use std::fmt;
use std::sync::LazyLock;
use time::PrimitiveDateTime;
use url::Url;

/// The number U2 knows a torrent by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TorrentId(pub u32);

impl fmt::Display for TorrentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// The number of a category, as in `torrents.php?cat=16`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Category(pub u16);

impl Category {
    pub const U2_RIP: Self = Self(9);
    pub const U2_RBD: Self = Self(411);
    pub const WEB: Self = Self(413);
    pub const BDRIP: Self = Self(12);
    pub const DVDRIP: Self = Self(13);
    pub const HDTV: Self = Self(14);
    pub const DVDISO: Self = Self(15);
    pub const BDMV: Self = Self(16);
    pub const LQRIP: Self = Self(17);
    /// 外挂结构.
    pub const EXTERNAL_STRUCTURE: Self = Self(410);
    pub const MODDED_BLURAY: Self = Self(412);
    pub const RAW_BOOK: Self = Self(21);
    pub const TRANSLATED_BOOK: Self = Self(22);
    pub const LOSSLESS_MUSIC: Self = Self(30);
    pub const OTHER: Self = Self(40);

    /// What U2 calls it; `None` for a number not listed here.
    pub const fn name(self) -> Option<&'static str> {
        match self {
            Self::U2_RIP => Some("U2-Rip"),
            Self::U2_RBD => Some("U2-RBD"),
            Self::WEB => Some("WEB"),
            Self::BDRIP => Some("BDRip"),
            Self::DVDRIP => Some("DVDRip"),
            Self::HDTV => Some("HDTV"),
            Self::DVDISO => Some("DVDISO"),
            Self::BDMV => Some("BDMV"),
            Self::LQRIP => Some("LQRip"),
            Self::EXTERNAL_STRUCTURE => Some("外挂结构"),
            Self::MODDED_BLURAY => Some("Modded Blu-ray"),
            Self::RAW_BOOK => Some("Raw Book"),
            Self::TRANSLATED_BOOK => Some("Translated Book"),
            Self::LOSSLESS_MUSIC => Some("Lossless Music"),
            Self::OTHER => Some("Other"),
            Self(_) => None,
        }
    }
}

/// What of a torrent is searched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum SearchArea {
    #[default]
    Title = 0,
    Description = 1,
    Uploader = 3,
    Anidb = 4,
    InfoHash = 5,
}

/// How the keywords of a search are matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum MatchMode {
    #[default]
    All = 0,
    Any = 1,
    Exact = 2,
}

/// Whether anyone seeds the torrent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum SeedFilter {
    #[default]
    All = 0,
    Seeded = 1,
    Dead = 2,
}

/// Whether the member bookmarked the torrent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum BookmarkFilter {
    #[default]
    All = 0,
    Bookmarked = 1,
    NotBookmarked = 2,
}

/// How a torrent's traffic counts for the member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Promotion {
    /// As it is.
    Normal = 1,
    /// Downloads don't count.
    Free = 2,
    DoubleUpload = 3,
    DoubleUploadFree = 4,
    HalfDownload = 5,
    DoubleUploadHalfDownload = 6,
    /// Downloads count 30%.
    ThirtyPercentDownload = 7,
    /// Any other pair of factors.
    Custom = 8,
}

impl Promotion {
    /// The promotion the icon of class `class` stands for.
    fn of_icon(class: &str) -> Option<Self> {
        match class {
            "pro_free" => Some(Self::Free),
            "pro_2up" => Some(Self::DoubleUpload),
            "pro_free2up" => Some(Self::DoubleUploadFree),
            "pro_50pctdown" => Some(Self::HalfDownload),
            "pro_50pctdown2up" => Some(Self::DoubleUploadHalfDownload),
            "pro_30pctdown" => Some(Self::ThirtyPercentDownload),
            "pro_custom" => Some(Self::Custom),
            _ => None,
        }
    }
}

/// The column torrents are sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SortBy {
    Title = 1,
    Comments = 3,
    UploadedAt = 4,
    Size = 5,
    Snatched = 6,
    Seeders = 7,
    Leechers = 8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortOrder {
    Ascending,
    Descending,
}

/// A search for torrents. The default one lists every torrent.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TorrentSearch {
    pub keywords: String,
    pub area: SearchArea,
    pub mode: MatchMode,
    /// Torrents of any of these; of every category when empty.
    pub categories: Vec<Category>,
    pub seeds: SeedFilter,
    /// Only torrents with this promotion.
    pub promotion: Option<Promotion>,
    pub bookmarks: BookmarkFilter,
    /// U2's own order, the newest first, when `None`.
    pub sort: Option<(SortBy, SortOrder)>,
    /// The first page is 0.
    pub page: u32,
}

impl TorrentSearch {
    /// Torrents with every one of `keywords` in the title.
    pub fn new(keywords: impl Into<String>) -> Self {
        Self {
            keywords: keywords.into(),
            ..Self::default()
        }
    }

    /// The address the search form of `base` leads to.
    pub(crate) fn url(&self, base: &Url) -> Result<Url, Error> {
        let mut url = base.join("torrents.php")?;
        let mut query = url.query_pairs_mut();
        for Category(id) in &self.categories {
            query.append_pair(&format!("cat{id}"), "1");
        }
        let promotion = self.promotion.map_or(0, |promotion| promotion as u8);
        query
            .append_pair("incldead", &(self.seeds as u8).to_string())
            .append_pair("spstate", &promotion.to_string())
            .append_pair("inclbookmarked", &(self.bookmarks as u8).to_string())
            .append_pair("search", &self.keywords)
            .append_pair("search_area", &(self.area as u8).to_string())
            .append_pair("search_mode", &(self.mode as u8).to_string());
        if let Some((by, order)) = self.sort {
            let order = match order {
                SortOrder::Ascending => "asc",
                SortOrder::Descending => "desc",
            };
            query
                .append_pair("sort", &(by as u8).to_string())
                .append_pair("type", order);
        }
        if self.page > 0 {
            query.append_pair("page", &self.page.to_string());
        }
        drop(query);
        Ok(url)
    }
}

/// A torrent as a search lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Torrent {
    pub id: TorrentId,
    pub title: String,
    /// The line below the title.
    pub subtitle: Option<String>,
    pub category: Category,
    pub anidb_id: Option<u32>,
    pub promotion: Promotion,
    /// When the promotion ends, in the member's time zone; `None` also when
    /// U2 names no end.
    pub promotion_ends_at: Option<PrimitiveDateTime>,
    /// In the member's time zone.
    pub uploaded_at: PrimitiveDateTime,
    /// In bytes, as exact as the three decimals U2 shows.
    pub size: u64,
    pub comments: u32,
    pub seeders: u32,
    pub leechers: u32,
    /// How often it was downloaded to the end.
    pub snatched: u32,
}

static FORM: LazyLock<Selector> = LazyLock::new(|| selector(r#"form[name="searchbox"]"#));
static ROW: LazyLock<Selector> = LazyLock::new(|| selector("table.torrents > tbody > tr"));
static HEADING: LazyLock<Selector> = LazyLock::new(|| selector("td.colhead"));
static CATEGORY: LazyLock<Selector> = LazyLock::new(|| selector(r#"a[href*="cat="]"#));
static TITLE: LazyLock<Selector> =
    LazyLock::new(|| selector(r#"a[href*="details.php?id="][title]"#));
static SUBTITLE: LazyLock<Selector> = LazyLock::new(|| selector("span.tooltip"));
static PROMOTION: LazyLock<Selector> = LazyLock::new(|| selector(r#"img[class^="pro_"]"#));
static ANIDB: LazyLock<Selector> = LazyLock::new(|| selector(r#"a[href*="anidb.net/a"]"#));

/// The torrents on the page `body`. A search that found nothing has the
/// search form and no table.
pub fn parse(body: &str) -> Result<SearchPage<Torrent>, Error> {
    let page = page::read(body)?;
    if page.select(&FORM).next().is_none() {
        return Err(Error::Page("search form for torrents"));
    }
    let mut torrents = Vec::new();
    for row in page.select(&ROW) {
        if first(row, &HEADING).is_none() {
            torrents.push(torrent(row)?);
        }
    }
    page::search_page(torrents, body)
}

fn torrent(row: ElementRef<'_>) -> Result<Torrent, Error> {
    let cells: Vec<_> = row.child_elements().collect();
    let [
        category,
        name,
        comments,
        uploaded_at,
        length,
        seeders,
        leechers,
        snatched,
        ..,
    ] = cells[..]
    else {
        return Err(Error::Page("row of a torrent"));
    };
    let title = first(name, &TITLE).ok_or(Error::Page("title of a torrent"))?;
    let promotion = match first(name, &PROMOTION) {
        Some(icon) => icon
            .attr("class")
            .and_then(Promotion::of_icon)
            .ok_or(Error::Page("promotion of a torrent"))?,
        None => Promotion::Normal,
    };
    Ok(Torrent {
        id: title
            .attr("href")
            .and_then(|href| parameter(href, "id"))
            .map(TorrentId)
            .ok_or(Error::Page("ID of a torrent"))?,
        title: title.attr("title").unwrap_or_default().to_owned(),
        subtitle: first(name, &SUBTITLE)
            .map(text)
            .filter(|subtitle| !subtitle.is_empty()),
        category: first(category, &CATEGORY)
            .and_then(|link| parameter(link.attr("href")?, "cat"))
            .and_then(|id| id.try_into().ok())
            .map(Category)
            .ok_or(Error::Page("category of a torrent"))?,
        anidb_id: first(name, &ANIDB)
            .and_then(|link| link.attr("href")?.rsplit_once("/a")?.1.parse().ok()),
        promotion,
        promotion_ends_at: time(name),
        uploaded_at: time(uploaded_at).ok_or(Error::Page("upload time of a torrent"))?,
        size: size(length).ok_or(Error::Page("size of a torrent"))?,
        comments: count(comments).ok_or(Error::Page("comments of a torrent"))?,
        seeders: count(seeders).ok_or(Error::Page("seeders of a torrent"))?,
        leechers: count(leechers).ok_or(Error::Page("leechers of a torrent"))?,
        snatched: count(snatched).ok_or(Error::Page("downloads of a torrent"))?,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use time::macros::datetime;

    const PAGE: &str = include_str!("../tests/fixtures/torrents.html");

    #[test]
    fn the_address_is_the_one_the_form_leads_to() {
        let base = Url::parse("https://u2.dmhy.org/").unwrap();
        let mut search = TorrentSearch {
            categories: vec![Category::BDMV, Category::LOSSLESS_MUSIC],
            seeds: SeedFilter::Seeded,
            ..TorrentSearch::new("葬送のフリーレン")
        };
        let form = "https://u2.dmhy.org/torrents.php?cat16=1&cat30=1&incldead=1&spstate=0\
            &inclbookmarked=0&search=%E8%91%AC%E9%80%81%E3%81%AE%E3%83%95%E3%83%AA%E3%83%BC\
            %E3%83%AC%E3%83%B3&search_area=0&search_mode=0";
        assert_eq!(search.url(&base).unwrap().as_str(), form);

        search.sort = Some((SortBy::Title, SortOrder::Ascending));
        search.page = 2;
        assert_eq!(
            search.url(&base).unwrap().as_str(),
            format!("{form}&sort=1&type=asc&page=2")
        );
    }

    #[test]
    fn every_torrent_of_a_page_is_read() {
        let found = parse(PAGE).unwrap();
        assert_eq!(found.last_page, 3);
        let ids: Vec<_> = found.items.iter().map(|torrent| torrent.id.0).collect();
        assert_eq!(ids, [66652, 65709, 61844, 56585, 57871, 65759]);

        assert_eq!(
            found.items[1],
            Torrent {
                id: TorrentId(65709),
                title: "[葬送的芙莉蓮 第二季][Sousou no Frieren Season 02 / Frieren: Beyond \
                    Journey`s End Season 02][葬送のフリーレン 第2期][BDMV][1080p]\
                    [Vol.1-Vol.3 Fin][JP]"
                    .to_owned(),
                subtitle: Some("self-rip".to_owned()),
                category: Category::BDMV,
                anidb_id: Some(18886),
                promotion: Promotion::DoubleUploadFree,
                promotion_ends_at: Some(datetime!(2026-12-23 21:29:06)),
                uploaded_at: datetime!(2026-08-03 23:06:57),
                size: 103_944_651_014,
                comments: 0,
                seeders: 65,
                leechers: 3,
                snatched: 408,
            }
        );
        let promotions: Vec<_> = found
            .items
            .iter()
            .map(|torrent| torrent.promotion)
            .collect();
        assert_eq!(
            promotions[2..4],
            [Promotion::Normal, Promotion::DoubleUploadHalfDownload]
        );
        assert_eq!(found.items[2].comments, 2);
        assert_eq!(found.items[4].snatched, 1250);
        // No line below the title, and no AniDB entry.
        assert_eq!(found.items[5].subtitle, None);
        assert_eq!(found.items[5].anidb_id, None);
    }

    #[test]
    fn nothing_found_differs_from_another_page() {
        let (before, rest) = PAGE.split_once(r#"<table class="torrents""#).unwrap();
        let (_, after) = rest.rsplit_once("</table>").unwrap();
        let nothing = parse(&format!("{before}{after}")).unwrap();
        assert!(nothing.items.is_empty());

        let details = include_str!("../tests/fixtures/details.html");
        assert!(matches!(parse(details), Err(Error::Page(_))));
    }

    #[test]
    fn a_row_that_changed_is_an_error() {
        let changed = PAGE.replace("pro_2up", "pro_3up");
        assert!(matches!(parse(&changed), Err(Error::Page(_))));
    }
}
