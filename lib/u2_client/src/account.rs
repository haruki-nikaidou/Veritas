use crate::Error;
use crate::page::{self, bytes, selector, ucoin};
use rust_decimal::Decimal;
use scraper::{Html, Selector};
use std::sync::LazyLock;
use url::Url;

/// What the member has, as the head of every page shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// In bytes, as exact as the three decimals U2 shows.
    pub uploaded: u64,
    /// In bytes, as exact as the three decimals U2 shows.
    pub downloaded: u64,
    pub ucoin: Decimal,
}

static UPLOADED: LazyLock<Selector> = LazyLock::new(|| selector("#info_block .color_uploaded"));
static DOWNLOADED: LazyLock<Selector> = LazyLock::new(|| selector("#info_block .color_downloaded"));
static UCOIN: LazyLock<Selector> = LazyLock::new(|| selector("#info_block .ucoin-notation"));

/// The front page, which has the head and little else.
pub fn url(base: &Url) -> Result<Url, Error> {
    Ok(base.join("index.php")?)
}

/// The account of the member who sees the page `body`.
pub fn parse(body: &str) -> Result<Account, Error> {
    of(&page::read(body)?)
}

/// The account of the member who sees `page`.
pub fn of(page: &Html) -> Result<Account, Error> {
    Ok(Account {
        uploaded: size_after(page, &UPLOADED).ok_or(Error::Page("uploaded amount"))?,
        downloaded: size_after(page, &DOWNLOADED).ok_or(Error::Page("downloaded amount"))?,
        ucoin: page
            .select(&UCOIN)
            .next()
            .and_then(ucoin)
            .ok_or(Error::Page("UCoin"))?,
    })
}

/// The size in the text right after `label`.
fn size_after(page: &Html, label: &Selector) -> Option<u64> {
    let label = page.select(label).next()?;
    bytes(label.next_sibling()?.value().as_text()?)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_head_of_a_page_is_read() {
        let page = include_str!("../tests/fixtures/magic.html");
        assert_eq!(
            parse(page).unwrap(),
            Account {
                uploaded: 1_374_389_534_720,
                downloaded: 550_292_684_800,
                ucoin: Decimal::new(123_456_789, 2),
            }
        );
        let changed = page.replace("color_downloaded", "color_other");
        assert!(matches!(parse(&changed), Err(Error::Page(_))));
    }
}
