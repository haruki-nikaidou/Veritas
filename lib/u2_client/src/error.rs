use reqwest::StatusCode;
use rust_decimal::Decimal;

/// Why U2 could not be asked, or its answer not be read.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the cookie is empty or has a character no cookie can have")]
    InvalidCookie,
    /// The cookie is wrong or expired: U2 answered as it does a guest.
    #[error("U2 does not see a signed-in member; the cookie may have expired")]
    NotSignedIn,
    #[error("U2 answered {0}")]
    Status(StatusCode),
    /// A redirect other than to the sign-in page. It is not followed.
    #[error("U2 redirected to `{path}`")]
    Redirect { path: String },
    /// The page is not the expected one: U2 shows a message instead (there
    /// is no such torrent), or its markup changed.
    #[error("the page of U2 has no readable {0}")]
    Page(&'static str),
    /// U2's own words, in the member's language.
    #[error("U2 refused: {0}")]
    Refused(String),
    /// The member has too little UCoin for a magic; nothing was sent.
    #[error("the magic costs {cost} UCoin, more than the member has")]
    InsufficientUCoin { cost: Decimal },
    #[error("not a URL: {0}")]
    Url(#[from] url::ParseError),
    /// Without the URL, which holds what was searched for.
    #[error("U2 cannot be reached: {0}")]
    Http(#[source] reqwest::Error),
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        Self::Http(error.without_url())
    }
}
