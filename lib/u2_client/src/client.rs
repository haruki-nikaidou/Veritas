use crate::queue::Queue;
use crate::{
    Account, Error, Magic, MagicForm, MagicQuote, SearchPage, Subtitle, SubtitleFile, SubtitleId,
    SubtitleSearch, Torrent, TorrentId, TorrentLink, TorrentSearch, account, file, link, magic,
    subtitle, torrent,
};
use bytes::Bytes;
use reqwest::cookie::Jar;
use reqwest::header::{
    ACCEPT_LANGUAGE, HeaderMap, HeaderName, HeaderValue, LOCATION, ORIGIN, REFERER,
};
use reqwest::{RequestBuilder, Response};
use std::borrow::Cow;
use std::sync::Arc;
use std::time::Duration;
use url::Url;

/// The least time between the end of one request and the start of the next.
pub const REQUEST_INTERVAL: Duration = Duration::from_secs(10);

const BASE_URL: &str = "https://u2.dmhy.org/";
/// The cookie of a signed-in session.
const SESSION_COOKIE: &str = "nexusphp_u2";
/// Firefox on Linux.
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:162.0) Gecko/20100101 Firefox/162.0";
/// How long one request may take, from connecting to the end of the answer.
const TIMEOUT: Duration = Duration::from_secs(60);

/// A member's session at U2. Clones share the session and the queue its
/// requests wait in.
#[derive(Clone)]
pub struct U2Client {
    http: reqwest::Client,
    base: Url,
    queue: Arc<Queue>,
}

/// A successful answer of U2, received to its end.
pub struct Answer {
    pub headers: HeaderMap,
    pub body: Bytes,
}

impl Answer {
    /// The body of a page or of JSON; U2 writes both in UTF-8.
    pub fn text(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(&self.body)
    }
}

/// What Firefox sends when a link is clicked, beside [`browser_headers`].
const PAGE_HEADERS: [(&str, &str); 5] = [
    (
        "accept",
        "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
    ),
    ("upgrade-insecure-requests", "1"),
    ("sec-fetch-dest", "document"),
    ("sec-fetch-mode", "navigate"),
    ("sec-fetch-user", "?1"),
];
/// What it sends when a script of the page asks for JSON, with jQuery.
const SCRIPT_HEADERS: [(&str, &str); 4] = [
    ("accept", "application/json, text/javascript, */*; q=0.01"),
    ("x-requested-with", "XMLHttpRequest"),
    ("sec-fetch-dest", "empty"),
    ("sec-fetch-mode", "cors"),
];

/// The headers Firefox sends with every request inside a site.
fn browser_headers() -> HeaderMap {
    HeaderMap::from_iter([
        (ACCEPT_LANGUAGE, HeaderValue::from_static("en-US,en;q=0.5")),
        (
            HeaderName::from_static("sec-fetch-site"),
            HeaderValue::from_static("same-origin"),
        ),
    ])
}

/// Whether `value` can be the value of a cookie (RFC 6265, `cookie-octet`).
fn is_cookie_value(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !matches!(byte, b'"' | b',' | b';' | b'\\'))
}

/// Where a redirect leads. U2 sends guests to its front page or to the
/// sign-in page.
fn redirected(response: &Response) -> Error {
    let path = response
        .headers()
        .get(LOCATION)
        .and_then(|location| location.to_str().ok())
        .and_then(|location| response.url().join(location).ok())
        .map(|url| url.path().to_owned())
        .unwrap_or_default();
    match path.as_str() {
        "/login.php" | "/portal.php" => Error::NotSignedIn,
        _ => Error::Redirect { path },
    }
}

impl U2Client {
    /// A client signed in with `session`, the value of the cookie
    /// `nexusphp_u2` as the browser shows it. [`Error::InvalidCookie`] when
    /// no cookie can have that value; nothing is sent yet, so whether U2
    /// takes it shows with the first request.
    pub fn new(session: &str) -> Result<Self, Error> {
        Self::at(Url::parse(BASE_URL)?, session, REQUEST_INTERVAL)
    }

    /// A client signed in with another cookie whose requests wait in the
    /// same queue as this one's: replacing a cookie never sends two requests
    /// closer together than [`REQUEST_INTERVAL`]. Fails as [`Self::new`].
    pub fn with_session(&self, session: &str) -> Result<Self, Error> {
        Self::build(self.base.clone(), session, self.queue.clone())
    }

    fn at(base: Url, session: &str, interval: Duration) -> Result<Self, Error> {
        Self::build(base, session, Arc::new(Queue::new(interval)))
    }

    fn build(base: Url, session: &str, queue: Arc<Queue>) -> Result<Self, Error> {
        if !is_cookie_value(session) {
            return Err(Error::InvalidCookie);
        }
        let secure = match base.scheme() {
            "https" => "; Secure",
            _ => "",
        };
        // Cookies U2 sets later are kept too, as a browser does.
        let cookies = Jar::default();
        cookies.add_cookie_str(
            &format!("{SESSION_COOKIE}={session}; Path=/{secure}"),
            &base,
        );
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .default_headers(browser_headers())
            .cookie_provider(Arc::new(cookies))
            // A redirect and a retry are requests that would skip the queue.
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .timeout(TIMEOUT)
            .build()?;
        Ok(Self { http, base, queue })
    }

    /// The page or file at `url`, once it is this request's turn.
    async fn page(&self, url: Url) -> Result<Answer, Error> {
        self.get(url, &PAGE_HEADERS).await
    }

    /// What U2 answers at `url`, once it is this request's turn.
    async fn get(&self, url: Url, headers: &[(&str, &str)]) -> Result<Answer, Error> {
        self.send(self.http.get(url), headers).await
    }

    /// What U2 answers to the form `fields` of the page `from`, sent to
    /// `url` once it is this request's turn.
    async fn post(
        &self,
        url: Url,
        headers: &[(&str, &str)],
        from: &Url,
        fields: &[(String, String)],
    ) -> Result<Answer, Error> {
        let request = self
            .http
            .post(url)
            .header(ORIGIN, self.base.origin().ascii_serialization())
            .header(REFERER, from.as_str())
            .form(fields);
        self.send(request, headers).await
    }

    async fn send(
        &self,
        mut request: RequestBuilder,
        headers: &[(&str, &str)],
    ) -> Result<Answer, Error> {
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        self.queue
            .run(async {
                let mut response = request.send().await?;
                let status = response.status();
                if status.is_redirection() {
                    return Err(redirected(&response));
                }
                if !status.is_success() {
                    return Err(Error::Status(status));
                }
                Ok(Answer {
                    headers: std::mem::take(response.headers_mut()),
                    body: response.bytes().await?,
                })
            })
            .await
    }

    /// [`Self::subtitle_link`], inside the span of the caller.
    async fn find_subtitle_link(&self, id: SubtitleId) -> Result<Url, Error> {
        let url = subtitle::details_url(id, &self.base)?;
        let details = self.get(url, &SCRIPT_HEADERS).await?;
        subtitle::parse_link(&details.text(), id, &self.base)
    }

    /// What the member uploaded and downloaded so far, and their UCoin.
    #[tracing::instrument(name = "HTTP:U2.account", skip_all, err)]
    pub async fn account(&self) -> Result<Account, Error> {
        account::parse(&self.page(account::url(&self.base)?).await?.text())
    }

    /// The form for casting a magic on torrent `id`, which can tell what one
    /// costs. [`Error::Page`] when there is no such torrent.
    #[tracing::instrument(name = "HTTP:U2.magic_form", skip_all, err, fields(torrent = %id))]
    pub async fn magic_form(&self, id: TorrentId) -> Result<MagicForm, Error> {
        let page = self.page(magic::form_url(id, &self.base)?).await?;
        magic::parse_form(&page.text(), id)
    }

    /// The page with the form for casting a magic on torrent `id`, for the
    /// member's browser.
    pub fn magic_page(&self, id: TorrentId) -> Result<Url, Error> {
        magic::form_url(id, &self.base)
    }

    /// The exact UCoin `magic` consumes on the torrent of `form`. Nothing is
    /// cast or paid. [`Error::Refused`] when U2 does not take such a magic.
    #[tracing::instrument(name = "HTTP:U2.quote_magic", skip_all, err, fields(torrent = %form.torrent()))]
    pub async fn quote_magic(&self, form: &MagicForm, magic: &Magic) -> Result<MagicQuote, Error> {
        let from = magic::form_url(form.torrent(), &self.base)?;
        let url = magic::quote_url(&self.base)?;
        let fields = form.fields(magic);
        let answer = self.post(url, &SCRIPT_HEADERS, &from, &fields).await?;
        magic::parse_quote(&answer.text(), form.torrent(), fields)
    }

    /// Casts the magic of `quote`, which spends its cost and cannot be
    /// undone. U2 does not check whether a better magic makes it pointless.
    ///
    /// [`Error::InsufficientUCoin`] when it is not affordable; nothing is
    /// sent then. After any other error, or when the caller stops waiting,
    /// the magic may have been cast all the same: look at the torrent or at
    /// [`Self::account`] before casting it again.
    #[tracing::instrument(name = "HTTP:U2.cast_magic", skip_all, err, fields(torrent = %quote.torrent(), cost = %quote.cost()))]
    pub async fn cast_magic(&self, quote: MagicQuote) -> Result<(), Error> {
        if !quote.is_affordable() {
            return Err(Error::InsufficientUCoin { cost: quote.cost() });
        }
        let url = magic::form_url(quote.torrent, &self.base)?;
        let answer = self
            .post(url.clone(), &PAGE_HEADERS, &url, &quote.fields)
            .await?;
        magic::confirm(&answer.text())
    }

    /// One page of the torrents `search` finds.
    #[tracing::instrument(name = "HTTP:U2.search_torrents", skip_all, err)]
    pub async fn search_torrents(
        &self,
        search: &TorrentSearch,
    ) -> Result<SearchPage<Torrent>, Error> {
        torrent::parse(&self.page(search.url(&self.base)?).await?.text())
    }

    /// One page of the subtitles `search` finds.
    #[tracing::instrument(name = "HTTP:U2.search_subtitles", skip_all, err)]
    pub async fn search_subtitles(
        &self,
        search: &SubtitleSearch,
    ) -> Result<SearchPage<Subtitle>, Error> {
        subtitle::parse(&self.page(search.url(&self.base)?).await?.text())
    }

    /// The link to the file of subtitle `id`, an archive. Unlike a
    /// [`TorrentLink`] it carries no key: it works only with the member's
    /// cookie, as in the browser they are signed in with.
    /// [`Error::Refused`] when U2 says why there is none.
    #[tracing::instrument(name = "HTTP:U2.subtitle_link", skip_all, err, fields(subtitle = %id))]
    pub async fn subtitle_link(&self, id: SubtitleId) -> Result<Url, Error> {
        self.find_subtitle_link(id).await
    }

    /// The file of subtitle `id`. These are two requests, each waiting for
    /// its turn: one for the link, as [`Self::subtitle_link`], and one for
    /// the file. [`Error::Page`] when U2 sends a page instead of the file.
    #[tracing::instrument(name = "HTTP:U2.download_subtitle", skip_all, err, fields(subtitle = %id))]
    pub async fn download_subtitle(&self, id: SubtitleId) -> Result<SubtitleFile, Error> {
        let url = self.find_subtitle_link(id).await?;
        file::parse(self.page(url).await?)
    }

    /// The link to the file of torrent `id` that carries the member's key,
    /// from the torrent's page. [`Error::Page`] when there is no such
    /// torrent.
    #[tracing::instrument(name = "HTTP:U2.torrent_link", skip_all, err, fields(torrent = %id))]
    pub async fn torrent_link(&self, id: TorrentId) -> Result<TorrentLink, Error> {
        let page = self.page(link::details_url(id, &self.base)?).await?;
        link::parse(&page.text(), id, &self.base)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::{MagicAudience, MagicEffect};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::task::JoinHandle;

    /// A client of a server that gives `answers`, one per connection, and
    /// then the requests it was sent.
    async fn client(answers: Vec<String>) -> (U2Client, JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            let mut requests = Vec::new();
            for answer in answers {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    request.push(stream.read_u8().await.unwrap());
                }
                let mut request = String::from_utf8(request).unwrap();
                let length = request
                    .split_once("content-length: ")
                    .and_then(|(_, rest)| rest.split_once("\r\n"))
                    .map_or(0, |(length, _)| length.parse().unwrap());
                let mut body = vec![0; length];
                stream.read_exact(&mut body).await.unwrap();
                request.push_str(&String::from_utf8(body).unwrap());
                requests.push(request);
                stream.write_all(answer.as_bytes()).await.unwrap();
            }
            requests
        });
        let client = U2Client::at(base.parse().unwrap(), "abc%3D", Duration::ZERO).unwrap();
        (client, server)
    }

    fn answer(head: &str, body: &str) -> String {
        let length = body.len();
        format!("HTTP/1.1 {head}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}")
    }

    #[tokio::test]
    async fn requests_look_like_the_members_browser() {
        let (client, server) = client(vec![
            answer(
                "200 OK\r\nSet-Cookie: other=1; Path=/",
                include_str!("../tests/fixtures/torrents.html"),
            ),
            answer("200 OK", include_str!("../tests/fixtures/details.html")),
        ])
        .await;
        // Spawned: a service's futures must be `Send`.
        let link = tokio::spawn(async move {
            let found = client
                .search_torrents(&TorrentSearch::new("a"))
                .await
                .unwrap();
            client.torrent_link(found.items[1].id).await.unwrap()
        })
        .await
        .unwrap();
        assert_eq!(link.url().path(), "/download.php");

        let requests = server.await.unwrap();
        assert!(requests[0].starts_with("GET /torrents.php?incldead=0&"));
        assert!(requests[1].starts_with("GET /details.php?id=65709&hit=1 "));
        for request in &requests {
            assert!(request.contains(&format!("user-agent: {USER_AGENT}\r\n")));
            assert!(request.contains("nexusphp_u2=abc%3D"));
        }
        assert!(requests[1].contains("other=1"));
    }

    #[tokio::test]
    async fn a_redirect_is_not_followed() {
        let redirect = |to: &str| answer(&format!("302 Found\r\nLocation: {to}"), "");
        let (client, server) = client(vec![
            redirect("login.php?returnto=torrents.php"),
            redirect("/2fa.php"),
        ])
        .await;
        let search = SubtitleSearch::new("a");
        let guest = client.search_subtitles(&search).await;
        assert!(matches!(guest, Err(Error::NotSignedIn)), "{guest:?}");
        let other = client.search_subtitles(&search).await;
        assert!(
            matches!(&other, Err(Error::Redirect { path }) if path == "/2fa.php"),
            "{other:?}"
        );
        // Both answers were for searches: neither target was asked for.
        for request in server.await.unwrap() {
            assert!(request.starts_with("GET /subtitles.php?"), "{request}");
        }
    }

    #[tokio::test]
    async fn a_subtitle_link_is_asked_for_as_the_page_does() {
        let (client, server) = client(vec![answer("200 OK", r#"{"torrent_id":"7"}"#)]).await;
        let link = client.subtitle_link(SubtitleId(5473)).await.unwrap();
        assert_eq!(link.query(), Some("torrentid=7&subid=5473"));

        let requests = server.await.unwrap();
        assert!(requests[0].starts_with("GET /subtitles.php?ajax=3&id=5473 "));
        assert!(requests[0].contains("x-requested-with: XMLHttpRequest\r\n"));
        assert!(!requests[0].contains("upgrade-insecure-requests"));
    }

    #[tokio::test]
    async fn a_subtitle_is_downloaded_from_its_link() {
        let (client, server) = client(vec![
            answer("200 OK", r#"{"torrent_id":"7"}"#),
            answer(
                "200 OK\r\nContent-Type: application/octet-stream\r\n\
                    Content-Disposition: attachment; filename=\"a.zip\"",
                "PK",
            ),
        ])
        .await;
        let file = client.download_subtitle(SubtitleId(5473)).await.unwrap();
        assert_eq!(file.name.as_deref(), Some("a.zip"));
        assert_eq!(file.content, "PK");

        let requests = server.await.unwrap();
        assert!(requests[1].starts_with("GET /downloadsubs.php?torrentid=7&subid=5473 "));
        assert!(requests[1].contains("nexusphp_u2=abc%3D"));
    }

    #[tokio::test]
    async fn a_magic_is_quoted_and_then_cast_as_the_page_does() {
        let quoted = |status: &str| {
            let body =
                format!(r#"{{"status":"{status}","price":"<span title=\"36,466.40\"></span>"}}"#);
            answer("200 OK", &body)
        };
        let (client, server) = client(vec![
            answer("200 OK", include_str!("../tests/fixtures/magic.html")),
            quoted("operational"),
            answer("200 OK", "<script>location.href='promotion.php';</script>"),
            quoted("insufficient"),
        ])
        .await;
        let magic = Magic::new(MagicAudience::Myself, MagicEffect::Free, 24);
        // Spawned: a service's futures must be `Send`.
        let unaffordable = tokio::spawn(async move {
            let form = client.magic_form(TorrentId(65709)).await.unwrap();
            let quote = client.quote_magic(&form, &magic).await.unwrap();
            client.cast_magic(quote).await.unwrap();
            let quote = client.quote_magic(&form, &magic).await.unwrap();
            client.cast_magic(quote).await
        })
        .await
        .unwrap();
        assert!(
            matches!(unaffordable, Err(Error::InsufficientUCoin { .. })),
            "{unaffordable:?}"
        );

        // The unaffordable one was not sent: the server had four requests.
        let requests = server.await.unwrap();
        assert!(requests[0].starts_with("GET /promotion.php?action=magic&torrent=65709 "));
        assert!(requests[1].starts_with("POST /promotion.php?test=1 "));
        assert!(requests[1].contains("x-requested-with: XMLHttpRequest\r\n"));
        assert!(requests[2].starts_with("POST /promotion.php?action=magic&torrent=65709 "));
        for request in &requests[1..3] {
            assert!(request.contains("origin: http://127.0.0.1:"));
            assert!(request.contains("/promotion.php?action=magic&torrent=65709\r\n"));
            assert!(request.contains("_csrf=v1.0.0.token&action=magic&"));
            assert!(request.contains("&user=SELF&user_other=&start=0&hours=24&promotion=2&"));
        }
    }

    #[tokio::test]
    async fn another_cookie_waits_in_the_same_queue() {
        let (client, server) = client(vec![answer(
            "200 OK",
            include_str!("../tests/fixtures/magic.html"),
        )])
        .await;
        assert!(matches!(
            client.with_session("a b"),
            Err(Error::InvalidCookie)
        ));
        let other = client.with_session("xyz").unwrap();
        assert!(Arc::ptr_eq(&client.queue, &other.queue));
        other.account().await.unwrap();

        let requests = server.await.unwrap();
        assert!(requests[0].contains("nexusphp_u2=xyz\r\n"));
    }

    #[test]
    fn a_value_no_cookie_can_have_is_refused() {
        for value in ["", "a;b", "a b", "a\r\nb", "é"] {
            assert!(
                matches!(U2Client::new(value), Err(Error::InvalidCookie)),
                "{value:?}"
            );
        }
    }
}
