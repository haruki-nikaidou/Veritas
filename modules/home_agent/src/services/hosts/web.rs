//! `web`: searching the web with the configured backend, and fetching
//! public pages when the conversation has internet access.

use super::{answer, args, method, no_such_method, thrown};
use crate::entities::db::session::SessionId;
use crate::services::files::path_of;
use crate::services::web::WebService;
use agent_fs::Vfs;
use automation_script::{HostError, HostFuture, HostObject, MethodSpec};
use bytes::Bytes;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use service_storage::services::grant::AgentFile;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// The most characters of a page a fetch answers.
const MAX_TEXT_CHARS: usize = 100_000;

#[derive(Deserialize, JsonSchema)]
struct SearchArgs {
    query: String,
    /// 1 to 10; default 5.
    limit: Option<u32>,
}

#[derive(Deserialize, JsonSchema)]
struct FetchArgs {
    /// A public http(s) URL.
    url: String,
    /// `GET` (default) or `POST`.
    method: Option<String>,
    /// At most 20 request headers.
    #[serde(default)]
    headers: BTreeMap<String, String>,
    /// The request body, at most 1 MiB.
    body: Option<String>,
    /// Store the response body as this file, under /session or /home,
    /// instead of answering it.
    save_to: Option<SavedFile>,
    /// Answer HTML as it is instead of as Markdown.
    #[serde(default)]
    raw: bool,
}

/// A FileVFD of this conversation's files, as the script hands it.
#[derive(Deserialize)]
struct SavedFile {
    #[serde(rename = "$vfd")]
    file: AgentFile,
}

impl JsonSchema for SavedFile {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "FileVFD".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "x-vfd": ["FileVFD"] })
    }
}

#[derive(Serialize, JsonSchema)]
struct Hit {
    title: String,
    url: String,
    snippet: String,
}

#[derive(Serialize, JsonSchema)]
struct StoredFile {
    path: String,
    size_bytes: u64,
    modified: String,
}

#[derive(Serialize, JsonSchema)]
#[serde(untagged)]
enum Response {
    /// Without `save_to`.
    Page {
        status: u16,
        content_type: Option<String>,
        /// HTML as Markdown unless `raw`, at most 100 000 characters.
        text: String,
        /// Whether `text` was cut.
        truncated: bool,
    },
    /// With `save_to`.
    Stored {
        status: u16,
        content_type: Option<String>,
        saved: StoredFile,
        size_bytes: usize,
    },
}

/// `text` cut to its first `chars` characters, and whether it was cut.
fn cut(text: String, chars: usize) -> (String, bool) {
    match text.char_indices().nth(chars) {
        Some((end, _)) => (text[..end].to_owned(), true),
        None => (text, false),
    }
}

/// HTML to Markdown, leaving out what a reader never sees as text.
static MARKDOWN: LazyLock<htmd::HtmlToMarkdown> = LazyLock::new(|| {
    htmd::HtmlToMarkdown::builder()
        .skip_tags(vec![
            "head", "script", "style", "noscript", "template", "svg",
        ])
        .build()
});

/// `html` as Markdown; the HTML itself when it cannot be read.
fn markdown(html: String) -> String {
    MARKDOWN.convert(html.as_str()).unwrap_or(html)
}

/// The `web` global of one conversation.
pub struct WebHost {
    web: WebService,
    vfs: Vfs,
    session: SessionId,
    /// Whether a search backend is configured.
    search: bool,
    /// Whether the conversation has internet access.
    internet: bool,
}

impl WebHost {
    pub const fn new(
        web: WebService,
        vfs: Vfs,
        session: SessionId,
        search: bool,
        internet: bool,
    ) -> Self {
        Self {
            web,
            vfs,
            session,
            search,
            internet,
        }
    }

    async fn call(&self, method: &str, arguments: Vec<Value>) -> Result<Value, HostError> {
        match method {
            "search" if self.search => {
                let SearchArgs { query, limit } = args(arguments)?;
                let hits = self
                    .web
                    .search(&query, limit.unwrap_or(5))
                    .await
                    .map_err(thrown)?;
                let hits: Vec<Hit> = hits
                    .into_iter()
                    .map(|hit| Hit {
                        title: hit.title,
                        url: hit.url,
                        snippet: hit.snippet,
                    })
                    .collect();
                answer(hits)
            }
            "fetch" if self.internet => answer(self.fetch(args(arguments)?).await?),
            other => Err(no_such_method(other)),
        }
    }

    async fn fetch(&self, request: FetchArgs) -> Result<Response, HostError> {
        let headers: Vec<(String, String)> = request.headers.into_iter().collect();
        let fetched = self
            .web
            .fetch(
                &request.url,
                request.method.as_deref().unwrap_or("GET"),
                &headers,
                request.body.map(Bytes::from),
            )
            .await
            .map_err(HostError::new)?;
        if let Some(SavedFile { file }) = request.save_to {
            let path = path_of(self.session, &file)
                .ok_or_else(|| HostError::new("save_to is a FileVFD of this conversation"))?;
            let size_bytes = fetched.body.len();
            let saved = self.vfs.write(&path, fetched.body).await.map_err(thrown)?;
            return Ok(Response::Stored {
                status: fetched.status,
                content_type: fetched.content_type,
                saved: StoredFile {
                    path: saved.path,
                    size_bytes: saved.size_bytes,
                    modified: base::ai::rfc3339(saved.modified),
                },
                size_bytes,
            });
        }
        let text = String::from_utf8_lossy(&fetched.body).into_owned();
        let html = fetched
            .content_type
            .as_deref()
            .is_some_and(|content_type| content_type.contains("html"));
        let text = if html && !request.raw {
            markdown(text)
        } else {
            text
        };
        let (text, truncated) = cut(text, MAX_TEXT_CHARS);
        Ok(Response::Page {
            status: fetched.status,
            content_type: fetched.content_type,
            text,
            truncated,
        })
    }
}

impl HostObject for WebHost {
    fn name(&self) -> &'static str {
        "web"
    }

    fn description(&self) -> &'static str {
        "The public web."
    }

    fn methods(&self) -> Vec<MethodSpec> {
        let mut methods = Vec::new();
        if self.search {
            methods.push(method::<SearchArgs, Vec<Hit>>("search", "Search the web."));
        }
        if self.internet {
            methods.push(method::<FetchArgs, Response>(
                "fetch",
                "Fetch a public URL; with `save_to`, store the body as that file instead of \
                 answering it.",
            ));
        }
        methods
    }

    fn call<'a>(&'a self, method: &'a str, args: Vec<Value>) -> HostFuture<'a> {
        Box::pin(self.call(method, args))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_as_markdown_has_no_styles_or_scripts() {
        let page = "<html><head><title>Example</title><style>body{margin:0}</style></head>\
                    <body><script>track()</script><h1>Example Domain</h1>\
                    <p>See <a href=\"https://iana.org\">more</a>.</p></body></html>";
        assert_eq!(
            markdown(page.to_owned()),
            "# Example Domain\n\nSee [more](https://iana.org)."
        );
    }
}
