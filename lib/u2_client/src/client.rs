use crate::queue::Queue;
use crate::{
    Error, SearchPage, Subtitle, SubtitleFile, SubtitleId, SubtitleSearch, Torrent, TorrentId,
    TorrentLink, TorrentSearch, file, link, subtitle, torrent,
};
use bytes::Bytes;
use reqwest::Response;
use reqwest::cookie::Jar;
use reqwest::header::{ACCEPT_LANGUAGE, HeaderMap, HeaderName, HeaderValue, LOCATION};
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

    fn at(base: Url, session: &str, interval: Duration) -> Result<Self, Error> {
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
        Ok(Self {
            http,
            base,
            queue: Arc::new(Queue::new(interval)),
        })
    }

    /// The page or file at `url`, once it is this request's turn.
    async fn page(&self, url: Url) -> Result<Answer, Error> {
        self.get(url, &PAGE_HEADERS).await
    }

    /// What U2 answers at `url`, once it is this request's turn.
    async fn get(&self, url: Url, headers: &[(&str, &str)]) -> Result<Answer, Error> {
        self.queue
            .run(async {
                let mut request = self.http.get(url);
                for (name, value) in headers {
                    request = request.header(*name, *value);
                }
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
                requests.push(String::from_utf8(request).unwrap());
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
