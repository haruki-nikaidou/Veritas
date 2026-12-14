//! Module configuration, stored in `base.module_config` and read through
//! [`ConfigLoader`](base::services::config::ConfigLoader).

use base::ModuleConfig;
use base::services::config::ConfigEntry;
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

/// Every setting of this module, seeded and edited by `manage-tool`.
pub const CONFIGS: &[ConfigEntry] = &[ConfigEntry::of::<McpServerConfig>()];

/// The well-known path of the protected resource metadata (RFC 9728 §3.1);
/// the path of the resource, if it has one, follows it.
pub const RESOURCE_METADATA_PATH: &str = "/.well-known/oauth-protected-resource";

/// `@mcp/server`: the MCP endpoint and who may call it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct McpServerConfig {
    /// The public URL of the MCP endpoint: the `resource` of its RFC 9728
    /// metadata, and what MCP clients are configured with.
    pub resource: ResourceUri,
    /// The OIDC applications (client IDs) whose access tokens the endpoint
    /// accepts.
    pub clients: Vec<Uuid>,
}

impl ModuleConfig for McpServerConfig {
    const CONFIG_PREFIX: &'static str = "@mcp";
    const CONFIG_KEY: &'static str = "server";
}

/// The URI of a protected resource: an `http` or `https` URL without
/// credentials, query, fragment or trailing `/`
/// (`https://veritas.example.com/mcp`), in the form `url` serializes it.
/// MCP clients compare it with the URL they were configured with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ResourceUri {
    uri: String,
    origin: String,
    metadata_url: String,
}

#[derive(Debug, thiserror::Error)]
#[error("{0:?} is not a resource URI such as `https://veritas.example.com/mcp`")]
pub struct InvalidResourceUri(String);

impl ResourceUri {
    pub fn as_str(&self) -> &str {
        &self.uri
    }

    /// The origin of the resource, as browsers send it in `Origin`.
    pub fn origin(&self) -> &str {
        &self.origin
    }

    /// Where the protected resource metadata is published: the well-known
    /// path at the origin, followed by the path of the resource.
    pub fn metadata_url(&self) -> &str {
        &self.metadata_url
    }
}

/// The default `MCP_LISTEN` port on this machine.
impl Default for ResourceUri {
    fn default() -> Self {
        Self {
            uri: "http://localhost:8001/mcp".to_owned(),
            origin: "http://localhost:8001".to_owned(),
            metadata_url: "http://localhost:8001/.well-known/oauth-protected-resource/mcp"
                .to_owned(),
        }
    }
}

impl TryFrom<String> for ResourceUri {
    type Error = InvalidResourceUri;

    fn try_from(uri: String) -> Result<Self, Self::Error> {
        let url = Url::parse(&uri).ok().filter(|url| {
            matches!(url.scheme(), "http" | "https")
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none()
                && !uri.ends_with('/')
                && url.as_str().trim_end_matches('/') == uri
        });
        let Some(url) = url else {
            return Err(InvalidResourceUri(uri));
        };
        let origin = url.origin().ascii_serialization();
        let path = match url.path() {
            "/" => "",
            path => path,
        };
        let metadata_url = format!("{origin}{RESOURCE_METADATA_PATH}{path}");
        Ok(Self {
            uri,
            origin,
            metadata_url,
        })
    }
}

impl From<ResourceUri> for String {
    fn from(resource: ResourceUri) -> Self {
        resource.uri
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_uris_are_canonical_urls_without_a_trailing_slash() {
        for good in [
            "https://veritas.example.com",
            "https://veritas.example.com/mcp",
            "http://localhost:8001/mcp",
        ] {
            assert!(ResourceUri::try_from(good.to_owned()).is_ok(), "{good}");
        }
        for bad in [
            "https://veritas.example.com/",
            "https://veritas.example.com/mcp/",
            "https://x/?a",
            "https://veritas.example.com#f",
            "https://user:pw@veritas.example.com",
            "ftp://veritas.example.com",
            "https://VERITAS.example.com",
            "https://veritas.example.com:443",
            "veritas.example.com",
        ] {
            assert!(ResourceUri::try_from(bad.to_owned()).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_metadata_url_inserts_the_well_known_path_before_the_resource_path() {
        let with_path = ResourceUri::try_from("https://h.example/mcp".to_owned()).unwrap();
        assert_eq!(with_path.origin(), "https://h.example");
        assert_eq!(
            with_path.metadata_url(),
            "https://h.example/.well-known/oauth-protected-resource/mcp"
        );
        let at_root = ResourceUri::try_from("https://h.example".to_owned()).unwrap();
        assert_eq!(
            at_root.metadata_url(),
            "https://h.example/.well-known/oauth-protected-resource"
        );
    }

    #[test]
    fn the_default_resource_is_what_parsing_it_gives() {
        let default = ResourceUri::default();
        let parsed = ResourceUri::try_from(default.as_str().to_owned()).unwrap();
        assert_eq!(parsed, default);
    }
}
