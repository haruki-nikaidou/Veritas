use crate::page::{self, parameter, selector};
use crate::{Error, TorrentId};
use scraper::Selector;
use std::fmt;
use std::sync::LazyLock;
use url::Url;

/// The address of a torrent file that works without the cookie, for a
/// BitTorrent client. It carries the member's passkey, so it is a secret:
/// `Debug` leaves the address out.
#[derive(Clone, PartialEq, Eq)]
pub struct TorrentLink(Url);

impl TorrentLink {
    pub const fn url(&self) -> &Url {
        &self.0
    }

    pub fn into_url(self) -> Url {
        self.0
    }
}

impl fmt::Debug for TorrentLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TorrentLink(..)")
    }
}

/// The links beside the torrent's file name. Links in its description,
/// which members write, have another class.
static LINK: LazyLock<Selector> =
    LazyLock::new(|| selector(r#"a.index[href*="download.php"][href*="passkey="]"#));

/// The details page of torrent `id`, as links to it on `base` are.
pub fn details_url(id: TorrentId, base: &Url) -> Result<Url, Error> {
    let mut url = base.join("details.php")?;
    url.query_pairs_mut()
        .append_pair("id", &id.to_string())
        .append_pair("hit", "1");
    Ok(url)
}

/// The link with the key of torrent `id` on its details page `body`: the
/// HTTPS one of the two it has.
pub fn parse(body: &str, id: TorrentId, base: &Url) -> Result<TorrentLink, Error> {
    let page = page::read(body)?;
    for link in page.select(&LINK) {
        let href = link.attr("href").unwrap_or_default();
        if parameter(href, "id") == Some(id.0) && parameter(href, "https") == Some(1) {
            let url = base.join(href)?;
            if url.origin() == base.origin() {
                return Ok(TorrentLink(url));
            }
        }
    }
    Err(Error::Page("download link with a key"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const PAGE: &str = include_str!("../tests/fixtures/details.html");
    const ID: TorrentId = TorrentId(65709);

    #[test]
    fn the_https_link_with_the_key_is_found() {
        let base = Url::parse("https://u2.dmhy.org/").unwrap();
        let link = parse(PAGE, ID, &base).unwrap();
        assert_eq!(
            link.url().as_str(),
            "https://u2.dmhy.org/download.php?id=65709\
                &passkey=0123456789abcdef0123456789abcdef&https=1"
        );
        assert!(!format!("{link:?}").contains("0123"));
    }

    #[test]
    fn a_link_of_another_torrent_or_site_is_not_taken() {
        let base = Url::parse("https://u2.dmhy.org/").unwrap();
        assert!(matches!(
            parse(PAGE, TorrentId(1), &base),
            Err(Error::Page(_))
        ));
        let elsewhere = PAGE.replace("download.php", "https://example.com/download.php");
        assert!(matches!(parse(&elsewhere, ID, &base), Err(Error::Page(_))));
    }
}
