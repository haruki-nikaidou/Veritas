//! What the pages of U2 have in common, and how their cells are read.

use crate::Error;
use rust_decimal::Decimal;
use scraper::{ElementRef, Html, Selector};
use std::sync::LazyLock;
use time::PrimitiveDateTime;
use time::macros::format_description;
use url::form_urlencoded;

/// One page of what a search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchPage<T> {
    pub items: Vec<T>,
    /// The number of the last page. The first is 0.
    pub last_page: u32,
}

static LOGOUT: LazyLock<Selector> =
    LazyLock::new(|| selector(r#"#info_block a[href*="logout.php"]"#));
static TIME: LazyLock<Selector> = LazyLock::new(|| selector("time[title]"));

/// The selector `css`, which is written in this crate. The tests use every
/// one of them, so an invalid one never gets past them.
#[allow(clippy::expect_used)]
pub fn selector(css: &'static str) -> Selector {
    Selector::parse(css).expect("a selector of this crate is valid")
}

/// The page `body`. [`Error::NotSignedIn`] when it does not offer to sign
/// out, as every page a member sees does.
pub fn read(body: &str) -> Result<Html, Error> {
    let page = Html::parse_document(body);
    match page.select(&LOGOUT).next() {
        Some(_) => Ok(page),
        None => Err(Error::NotSignedIn),
    }
}

/// `items`, found on the page `body`, with the number of the last page: a
/// script at the end of the page names it.
pub fn search_page<T>(items: Vec<T>, body: &str) -> Result<SearchPage<T>, Error> {
    let last_page = body
        .rsplit_once("var maxpage=")
        .and_then(|(_, rest)| rest.split_once(';'))
        .and_then(|(number, _)| number.trim().parse().ok());
    match last_page {
        Some(last_page) => Ok(SearchPage { items, last_page }),
        // Nothing found, nothing to turn over.
        None if items.is_empty() => Ok(SearchPage {
            items,
            last_page: 0,
        }),
        None => Err(Error::Page("number of pages")),
    }
}

pub fn first<'a>(element: ElementRef<'a>, selector: &Selector) -> Option<ElementRef<'a>> {
    element.select(selector).next()
}

/// The words in `element`, one space between them.
pub fn text(element: ElementRef<'_>) -> String {
    let mut text = String::new();
    for word in element.text().flat_map(str::split_whitespace) {
        if !text.is_empty() {
            text.push(' ');
        }
        text.push_str(word);
    }
    text
}

/// A count such as `1,250`.
pub fn count(element: ElementRef<'_>) -> Option<u32> {
    text(element).replace(',', "").parse().ok()
}

/// The number the parameter `name` of the link `href` is.
pub fn parameter(href: &str, name: &str) -> Option<u32> {
    let (_, query) = href.split_once('?')?;
    let query = query.split('#').next()?;
    form_urlencoded::parse(query.as_bytes())
        .find(|(key, _)| key == name)
        .and_then(|(_, value)| value.parse().ok())
}

/// The exact time in `element`, whose text is only an age.
pub fn time(element: ElementRef<'_>) -> Option<PrimitiveDateTime> {
    let exact = first(element, &TIME)?.attr("title")?;
    let format = format_description!("[year]-[month]-[day] [hour]:[minute]:[second]");
    PrimitiveDateTime::parse(exact, format).ok()
}

/// A number such as `10.946` or `1,250.5`.
pub fn number(text: &str) -> Option<f64> {
    text.replace(',', "").parse().ok()
}

/// The exact UCoin in the title of `element`, whose text is split into
/// coins and rounded.
pub fn ucoin(element: ElementRef<'_>) -> Option<Decimal> {
    element.attr("title")?.replace(',', "").parse().ok()
}

/// The size in the text of `element`, in bytes.
pub fn size(element: ElementRef<'_>) -> Option<u64> {
    bytes(&text(element))
}

/// A size such as `85.378 GiB`, in bytes.
pub fn bytes(size: &str) -> Option<u64> {
    let (amount, unit) = size.trim().split_once(char::is_whitespace)?;
    let power = match unit {
        "B" => 0,
        "KiB" => 1,
        "MiB" => 2,
        "GiB" => 3,
        "TiB" => 4,
        "PiB" => 5,
        _ => return None,
    };
    Some((number(amount)? * 1024_f64.powi(power)).round() as u64)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_page_for_guests_is_not_signed_in() {
        let login = r#"<form method="post" action="takelogin.php"></form>"#;
        assert!(matches!(read(login), Err(Error::NotSignedIn)));
    }

    #[test]
    fn results_without_a_number_of_pages_are_refused() {
        assert_eq!(search_page::<u8>(vec![], "").unwrap().last_page, 0);
        assert!(matches!(search_page(vec![1], ""), Err(Error::Page(_))));
    }

    #[test]
    fn a_parameter_is_matched_by_its_whole_name() {
        let href = "https://u2.dmhy.org/details.php?hit=1&torrentid=7&id=65709#seeders";
        assert_eq!(parameter(href, "id"), Some(65709));
        assert_eq!(parameter("details.php", "id"), None);
    }

    #[test]
    fn a_size_is_in_bytes_and_its_unit_known() {
        let size_of = |html: &str| size(Html::parse_fragment(html).root_element());
        assert_eq!(size_of("1.500<br>GiB"), Some(1_610_612_736));
        assert_eq!(size_of("1,023.5&nbsp;KiB"), Some(1_048_064));
        assert_eq!(size_of("1.5 GB"), None);
    }
}
