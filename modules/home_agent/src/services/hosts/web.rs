//! `web`: searching the web with the configured backend, and fetching
//! public pages when the conversation has internet access.

use super::{args, entry, method, no_such_method, thrown};
use crate::entities::db::session::SessionId;
use crate::services::files::path_of;
use crate::services::web::WebService;
use agent_fs::Vfs;
use automation_script::{HostError, HostFuture, HostObject, MethodSpec};
use bytes::Bytes;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde_json::{Value, json};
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
    /// Store the response body as this FileVFD instead of answering it.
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
        json_schema!({ "description": "A FileVFD under /session or /home." })
    }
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
                Ok(Value::Array(
                    hits.into_iter()
                        .map(|hit| json!({ "title": hit.title, "url": hit.url, "snippet": hit.snippet }))
                        .collect(),
                ))
            }
            "fetch" if self.internet => self.fetch(args(arguments)?).await,
            other => Err(no_such_method(other)),
        }
    }

    async fn fetch(&self, request: FetchArgs) -> Result<Value, HostError> {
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
            return Ok(json!({
                "status": fetched.status,
                "content_type": fetched.content_type,
                "saved": entry(saved),
                "size_bytes": size_bytes,
            }));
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
        Ok(json!({
            "status": fetched.status,
            "content_type": fetched.content_type,
            "text": text,
            "truncated": truncated,
        }))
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
            methods.push(method::<SearchArgs>(
                "search",
                "Search the web: `[{title, url, snippet}]`.",
            ));
        }
        if self.internet {
            methods.push(method::<FetchArgs>(
                "fetch",
                "Fetch a public URL: `{status, content_type, text, truncated}`, HTML as \
                 Markdown, at most 100 000 characters. With `save_to`, a FileVFD, stores the \
                 body as that file instead: `{status, content_type, saved, size_bytes}`.",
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
