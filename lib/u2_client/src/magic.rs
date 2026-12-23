//! Magic: a promotion a member puts on a torrent and pays for in UCoin.

use crate::page::{self, first, number, selector, text, ucoin};
use crate::{Account, Error, Promotion, TorrentId, account};
use rust_decimal::Decimal;
use scraper::{ElementRef, Html, Selector};
use serde_json::Value;
use std::sync::LazyLock;
use time::PrimitiveDateTime;
use url::Url;

/// Whose traffic a magic changes. The more members, the more it costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MagicAudience {
    Everyone,
    /// Only the member who casts it.
    Myself,
    /// Only the member with this ID.
    Member(u32),
}

/// What a magic does to the traffic of a torrent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MagicEffect {
    /// Downloads don't count.
    Free,
    DoubleUpload,
    DoubleUploadFree,
    HalfDownload,
    DoubleUploadHalfDownload,
    /// Downloads count 30%.
    ThirtyPercentDownload,
    /// Traffic counts this many times. U2 takes 1.3 to 2.33 for uploads and
    /// 0 to 0.8 for downloads, and 1 for the one that stays as it is.
    Custom {
        upload: f64,
        download: f64,
    },
}

impl MagicEffect {
    /// How many times uploads and downloads count.
    pub const fn ratios(self) -> (f64, f64) {
        match self {
            Self::Free => (1.0, 0.0),
            Self::DoubleUpload => (2.0, 1.0),
            Self::DoubleUploadFree => (2.0, 0.0),
            Self::HalfDownload => (1.0, 0.5),
            Self::DoubleUploadHalfDownload => (2.0, 0.5),
            Self::ThirtyPercentDownload => (1.0, 0.3),
            Self::Custom { upload, download } => (upload, download),
        }
    }

    /// The promotion a torrent under this magic has.
    pub const fn promotion(self) -> Promotion {
        match self {
            Self::Free => Promotion::Free,
            Self::DoubleUpload => Promotion::DoubleUpload,
            Self::DoubleUploadFree => Promotion::DoubleUploadFree,
            Self::HalfDownload => Promotion::HalfDownload,
            Self::DoubleUploadHalfDownload => Promotion::DoubleUploadHalfDownload,
            Self::ThirtyPercentDownload => Promotion::ThirtyPercentDownload,
            Self::Custom { .. } => Promotion::Custom,
        }
    }
}

/// A magic to cast on a torrent.
#[derive(Debug, Clone, PartialEq)]
pub struct Magic {
    pub audience: MagicAudience,
    pub effect: MagicEffect,
    /// How long it lasts. U2 takes 24 to 360 hours.
    pub hours: u16,
    /// In the member's time zone; at once when `None` or in the past.
    pub starts_at: Option<PrimitiveDateTime>,
    /// Words U2 shows with the magic; may be empty.
    pub comment: String,
}

impl Magic {
    /// A magic that starts at once, without a comment.
    pub const fn new(audience: MagicAudience, effect: MagicEffect, hours: u16) -> Self {
        Self {
            audience,
            effect,
            hours,
            starts_at: None,
            comment: String::new(),
        }
    }

    /// The fields a member fills in on the form.
    fn fields(&self) -> [(&'static str, String); 8] {
        let (user, member) = match self.audience {
            MagicAudience::Everyone => ("ALL", String::new()),
            MagicAudience::Myself => ("SELF", String::new()),
            MagicAudience::Member(id) => ("OTHER", id.to_string()),
        };
        let start = self.starts_at.map_or_else(
            || "0".to_owned(),
            |at| {
                let (hour, minute, second) = at.as_hms();
                format!("{} {hour:02}:{minute:02}:{second:02}", at.date())
            },
        );
        // The form sends these for every effect; they matter for this one.
        let (upload, download) = match self.effect {
            MagicEffect::Custom { upload, download } => (upload, download),
            _ => (1.0, 1.0),
        };
        [
            ("user", user.to_owned()),
            ("user_other", member),
            ("start", start),
            ("hours", self.hours.to_string()),
            ("promotion", (self.effect.promotion() as u8).to_string()),
            ("ur", upload.to_string()),
            ("dr", download.to_string()),
            ("comment", self.comment.clone()),
        ]
    }
}

/// The form for casting a magic on one torrent, with what its price depends
/// on. U2 takes it for some hours only, so it is not for keeping.
#[derive(Debug, Clone, PartialEq)]
pub struct MagicForm {
    torrent: TorrentId,
    account: Account,
    /// What the form sends beside the choices of the member.
    hidden: Vec<(String, String)>,
    base_everyone: f64,
    base_myself: f64,
    base_member: f64,
    /// How far the ratio of the whole site is from its real one.
    divergence: f64,
    /// The size of the torrent, in average torrents.
    relative_size: f64,
    /// The age of the torrent, in months.
    age: f64,
}

impl MagicForm {
    pub const fn torrent(&self) -> TorrentId {
        self.torrent
    }

    /// What the member had when the form was loaded.
    pub const fn account(&self) -> &Account {
        &self.account
    }

    /// The UCoin `magic` consumes, by the formula U2 publishes:
    ///
    /// `M × D × √(S/S₀) × (|2UR − 2|^1.5 + |2 − 2DR|²) × TTL^−0.8 × √H`
    ///
    /// Nothing is sent, so any number of magics can be compared. U2 shows
    /// what goes into the formula rounded, the age of the torrent to a tenth
    /// of a month, so this can be some percent off for a young torrent;
    /// [`U2Client::quote_magic`](crate::U2Client::quote_magic) has the exact
    /// cost. Nor is it known here whether U2 takes the magic at all.
    pub fn estimate_cost(&self, magic: &Magic) -> f64 {
        let base = match magic.audience {
            MagicAudience::Everyone => self.base_everyone,
            MagicAudience::Myself => self.base_myself,
            MagicAudience::Member(_) => self.base_member,
        };
        let (upload, download) = magic.effect.ratios();
        let effect = (2.0 * upload - 2.0).abs().powf(1.5) + (2.0 - 2.0 * download).powi(2);
        base * self.divergence
            // Small torrents cost as much as an average one, and new ones as
            // much as one a month old.
            * self.relative_size.max(1.0).sqrt()
            * effect
            * self.age.max(1.0).powf(-0.8)
            * f64::from(magic.hours).sqrt()
    }

    /// Everything the form sends for `magic`.
    pub(crate) fn fields(&self, magic: &Magic) -> Vec<(String, String)> {
        let chosen = magic.fields();
        self.hidden
            .iter()
            .cloned()
            .chain(chosen.map(|(name, value)| (name.to_owned(), value)))
            .collect()
    }
}

/// A magic U2 named the price of, ready to be cast with
/// [`U2Client::cast_magic`](crate::U2Client::cast_magic).
#[derive(Debug, PartialEq, Eq)]
pub struct MagicQuote {
    pub(crate) torrent: TorrentId,
    pub(crate) fields: Vec<(String, String)>,
    cost: Decimal,
    affordable: bool,
}

impl MagicQuote {
    pub const fn torrent(&self) -> TorrentId {
        self.torrent
    }

    /// The UCoin casting it consumes.
    pub const fn cost(&self) -> Decimal {
        self.cost
    }

    /// Whether the member had enough UCoin when U2 was asked.
    pub const fn is_affordable(&self) -> bool {
        self.affordable
    }
}

/// The page with the form for torrent `id`, which is also where it is sent.
pub fn form_url(id: TorrentId, base: &Url) -> Result<Url, Error> {
    let mut url = base.join("promotion.php")?;
    url.query_pairs_mut()
        .append_pair("action", "magic")
        .append_pair("torrent", &id.to_string());
    Ok(url)
}

/// Where the form is sent to learn the price only.
pub fn quote_url(base: &Url) -> Result<Url, Error> {
    Ok(base.join("promotion.php?test=1")?)
}

static HIDDEN: LazyLock<Selector> = LazyLock::new(|| {
    selector(r#"form:has(input[name="divergence"]) input[type="hidden"][name][value]"#)
});
/// The symbols of the formula, each at the start of its explanation.
static SYMBOL: LazyLock<Selector> = LazyLock::new(|| selector("li > b"));
static AMOUNT: LazyLock<Selector> = LazyLock::new(|| selector("[title]"));

/// The form for torrent `id` on its page `body`.
pub fn parse_form(body: &str, id: TorrentId) -> Result<MagicForm, Error> {
    let page = page::read(body)?;
    let hidden: Vec<_> = page
        .select(&HIDDEN)
        .filter_map(|input| {
            Some((
                input.attr("name")?.to_owned(),
                input.attr("value")?.to_owned(),
            ))
        })
        .collect();
    let field = |name: &str| {
        hidden
            .iter()
            .find(|(key, _)| key == name)
            .and_then(|(_, value)| number(value))
            .ok_or(Error::Page("form for a magic"))
    };
    Ok(MagicForm {
        torrent: id,
        account: account::of(&page)?,
        base_everyone: field("base_everyone")?,
        base_myself: field("base_self")?,
        base_member: field("base_other")?,
        divergence: field("divergence")?,
        relative_size: explained(&page, "S/S0").ok_or(Error::Page("relative size of a torrent"))?,
        age: explained(&page, "TTL").ok_or(Error::Page("age of a torrent"))?,
        hidden,
    })
}

/// The value of `symbol` for this torrent: the last number in what the page
/// says about it, in any language.
fn explained(page: &Html, symbol: &str) -> Option<f64> {
    let name = page
        .select(&SYMBOL)
        .find(|name| text(*name).starts_with(symbol))?;
    text(ElementRef::wrap(name.parent()?)?)
        .rsplit(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',')))
        .find_map(number)
}

/// The price U2 names in `body` for sending `fields`.
pub fn parse_quote(
    body: &str,
    torrent: TorrentId,
    fields: Vec<(String, String)>,
) -> Result<MagicQuote, Error> {
    const UNREADABLE: Error = Error::Page("price of a magic");
    let answer: Value = serde_json::from_str(body).map_err(|_| UNREADABLE)?;
    let affordable = match answer["status"].as_str() {
        Some("operational") => true,
        Some("insufficient") => false,
        Some("error") => {
            let message = answer["error"].as_str().ok_or(UNREADABLE)?;
            return Err(Error::Refused(message.to_owned()));
        }
        _ => return Err(UNREADABLE),
    };
    let price = Html::parse_fragment(answer["price"].as_str().ok_or(UNREADABLE)?);
    Ok(MagicQuote {
        torrent,
        fields,
        cost: first(price.root_element(), &AMOUNT)
            .and_then(ucoin)
            .ok_or(UNREADABLE)?,
        affordable,
    })
}

/// Whether `body` confirms that the magic was cast: U2 then sends a script
/// that leads on, and nothing else. It sends a whole page otherwise.
pub fn confirm(body: &str) -> Result<(), Error> {
    let answer = body.trim();
    if answer.starts_with("<script") && answer.ends_with("</script>") {
        return Ok(());
    }
    page::read(body)?;
    Err(Error::Page("confirmation of a magic"))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use time::macros::datetime;

    const PAGE: &str = include_str!("../tests/fixtures/magic.html");
    const ID: TorrentId = TorrentId(65709);

    fn assert_cost(form: &MagicForm, magic: &Magic, expected: f64) {
        let cost = form.estimate_cost(magic);
        assert!((cost - expected).abs() < 0.01, "{cost} is not {expected}");
    }

    #[test]
    fn the_cost_follows_the_formula_of_the_page() {
        let form = parse_form(PAGE, ID).unwrap();
        let everyone = Magic::new(MagicAudience::Everyone, MagicEffect::DoubleUploadFree, 120);
        assert_cost(&form, &everyone, 477_256.39);
        let mut myself = Magic::new(MagicAudience::Myself, MagicEffect::Free, 24);
        assert_cost(&form, &myself, 36_466.40);

        // The same ratios cost the same, however they are named.
        myself.effect = MagicEffect::Custom {
            upload: 1.0,
            download: 0.0,
        };
        assert_cost(&form, &myself, 36_466.40);
    }

    #[test]
    fn the_form_has_the_account_of_its_page() {
        assert_eq!(
            parse_form(PAGE, ID).unwrap().account(),
            &Account {
                uploaded: 1_374_389_534_720,
                downloaded: 550_292_684_800,
                ucoin: Decimal::new(123_456_789, 2),
            }
        );
    }

    #[test]
    fn small_and_new_torrents_cost_no_less_and_no_more() {
        let magic = Magic::new(MagicAudience::Member(1), MagicEffect::Free, 25);
        let page = PAGE
            .replace("このトレント：3.000", "このトレント：0.010")
            .replace("このトレント：4.9 ", "このトレント：0.1 ");
        let form = parse_form(&page, ID).unwrap();
        // 500 × 10.946 × 1 × 4 × 1 × 5
        assert_cost(&form, &magic, 109_460.0);
    }

    #[test]
    fn the_form_is_sent_whole() {
        let form = parse_form(PAGE, ID).unwrap();
        let magic = Magic {
            starts_at: Some(datetime!(2026-12-24 08:05:00)),
            comment: "a&b".to_owned(),
            ..Magic::new(
                MagicAudience::Member(7),
                MagicEffect::Custom {
                    upload: 2.33,
                    download: 0.0,
                },
                48,
            )
        };
        let fields = form.fields(&magic);
        let fields: Vec<_> = fields
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        assert_eq!(
            fields,
            [
                ("_csrf", "v1.0.0.token"),
                ("action", "magic"),
                ("divergence", "10.946"),
                ("base_everyone", "1200"),
                ("base_self", "350"),
                ("base_other", "500"),
                ("torrent", "65709"),
                ("tsize", "103944785740"),
                ("ttl", "145"),
                ("user", "OTHER"),
                ("user_other", "7"),
                ("start", "2026-12-24 08:05:00"),
                ("hours", "48"),
                ("promotion", "8"),
                ("ur", "2.33"),
                ("dr", "0"),
                ("comment", "a&b"),
            ]
        );
    }

    #[test]
    fn a_page_without_the_form_is_an_error() {
        let details = include_str!("../tests/fixtures/details.html");
        assert!(matches!(parse_form(details, ID), Err(Error::Page(_))));
    }

    #[test]
    fn a_quote_has_the_exact_price_or_the_reason_there_is_none() {
        let quote = |body: &str| parse_quote(body, ID, vec![]);
        let price = r#""price":"<span class=\"ucoin-notation\" title=\"33,682.66\"><span class=\"ucoin-symbol ucoin-gold\">3<\/span><\/span>""#;
        for (status, affordable) in [("operational", true), ("insufficient", false)] {
            let quote = quote(&format!(r#"{{"status":"{status}",{price}}}"#)).unwrap();
            assert_eq!(quote.cost(), Decimal::new(3_368_266, 2));
            assert_eq!(quote.is_affordable(), affordable);
        }

        let refused = quote(r#"{"status":"error","error":"24 hours at least"}"#);
        assert!(
            matches!(&refused, Err(Error::Refused(message)) if message == "24 hours at least"),
            "{refused:?}"
        );
        for body in [
            "<html></html>",
            r#"{"status":"operational","price":"free"}"#,
            &format!(r#"{{"status":"other",{price}}}"#),
        ] {
            assert!(matches!(quote(body), Err(Error::Page(_))), "{body}");
        }
    }

    #[test]
    fn only_the_script_alone_confirms_a_magic() {
        confirm("<script>window.location.href='promotion.php';</script>\n").unwrap();
        // The page has scripts too.
        assert!(matches!(confirm(PAGE), Err(Error::Page(_))));
        assert!(matches!(confirm("<html></html>"), Err(Error::NotSignedIn)));
    }
}
