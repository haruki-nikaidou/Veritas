//! The known sources: the hosts a member holding only `torrents.add` may
//! add `.torrent` URLs from.

use crate::config::SourcesConfig;
use crate::error::Error;
use crate::services::{BaseGuard, ManageGuard};
use base::services::config::{ConfigLoader, ConfigUpdater, LoadConfig, UpdateConfig};
use kanau::processor::Processor;
use url::Url;

const MAX_HOSTS: usize = 100;
const MAX_HOST_CHARS: usize = 253;

/// Reads and replaces the known sources, and tells which URLs are on one.
#[derive(Clone)]
pub struct SourceService {
    config: ConfigLoader,
    updater: ConfigUpdater,
}

impl SourceService {
    pub const fn new(config: ConfigLoader, updater: ConfigUpdater) -> Self {
        Self { config, updater }
    }
}

/// Whether `url` is an http(s) URL on one of `hosts` or on a subdomain of
/// one. `hosts` are lowercase, as [`SourceHosts`] stores them.
pub fn is_known(hosts: &[String], url: &Url) -> bool {
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    // `url` lowercases the host of an http(s) URL.
    let Some(host) = url.host_str() else {
        return false;
    };
    hosts.iter().any(|entry| {
        host == entry
            || host
                .strip_suffix(entry.as_str())
                .is_some_and(|subdomain| subdomain.ends_with('.'))
    })
}

/// A URL on a known source. Only [`Classify`] makes one: holding it proves
/// the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownUrl(Url);

impl KnownUrl {
    pub fn as_url(&self) -> &Url {
        &self.0
    }
}

impl From<KnownUrl> for Url {
    fn from(url: KnownUrl) -> Self {
        url.0
    }
}

/// Tell whether `url` is on a known source. Unguarded: it only decides which
/// rule adding the URL needs.
#[derive(Debug, Clone)]
pub struct Classify {
    pub url: Url,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Classified {
    Known(KnownUrl),
    Arbitrary(Url),
}

impl Processor<Classify> for SourceService {
    type Output = Classified;
    type Error = Error;

    #[tracing::instrument(name = "Service:Classify", skip_all, err)]
    async fn process(&self, input: Classify) -> Result<Classified, Error> {
        let sources = self
            .config
            .process(LoadConfig::<SourcesConfig>::new())
            .await?;
        Ok(if is_known(&sources.hosts, &input.url) {
            Classified::Known(KnownUrl(input.url))
        } else {
            Classified::Arbitrary(input.url)
        })
    }
}

/// The known hosts.
pub struct GetSources {
    pub guard: BaseGuard,
}

impl Processor<GetSources> for SourceService {
    type Output = Vec<String>;
    type Error = Error;

    #[tracing::instrument(name = "Service:GetSources", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: GetSources) -> Result<Vec<String>, Error> {
        let sources = self
            .config
            .process(LoadConfig::<SourcesConfig>::new())
            .await?;
        Ok(sources.hosts)
    }
}

/// A list of known hosts, checked: lowercase, sorted, without duplicates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceHosts(Vec<String>);

impl SourceHosts {
    /// Each entry trimmed and lowercased. `InvalidInput` for more than 100
    /// entries, or one that is not a host name: 1 to 253 characters of
    /// `a-z`, `0-9`, `.` and `-`, neither starting nor ending with `.` or
    /// `-`. So no scheme, port or path.
    pub fn parse(hosts: Vec<String>) -> Result<Self, Error> {
        if hosts.len() > MAX_HOSTS {
            return Err(base::Error::InvalidInput.into());
        }
        let mut checked = Vec::with_capacity(hosts.len());
        for host in hosts {
            let host = host.trim().to_ascii_lowercase();
            let edge = |c: char| c == '.' || c == '-';
            let valid = !host.is_empty()
                && host.len() <= MAX_HOST_CHARS
                && host
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || edge(c))
                && !host.starts_with(edge)
                && !host.ends_with(edge);
            if !valid {
                return Err(base::Error::InvalidInput.into());
            }
            checked.push(host);
        }
        checked.sort_unstable();
        checked.dedup();
        Ok(Self(checked))
    }
}

/// Replace the known hosts.
pub struct SetSources {
    pub guard: ManageGuard,
    pub hosts: SourceHosts,
}

impl Processor<SetSources> for SourceService {
    type Output = ();
    type Error = Error;

    #[tracing::instrument(name = "Service:SetSources", skip_all, err, fields(identity = %input.guard.subject().caller.subject()))]
    async fn process(&self, input: SetSources) -> Result<(), Error> {
        self.updater
            .process(UpdateConfig {
                value: SourcesConfig {
                    hosts: input.hosts.0,
                },
                by: Some(input.guard.subject().caller.clone()),
            })
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(url: &str) -> bool {
        is_known(&["nyaa.si".to_owned()], &Url::parse(url).unwrap())
    }

    #[test]
    fn a_url_on_a_known_host_or_its_subdomain_is_known() {
        for url in [
            "https://nyaa.si/x.torrent",
            "http://sub.nyaa.si/x",
            "HTTPS://NYAA.SI/x",
            "https://nyaa.si:8443/x",
        ] {
            assert!(known(url), "{url}");
        }
    }

    #[test]
    fn anything_else_is_not_known() {
        for url in [
            "https://evilnyaa.si/x",
            "https://nyaa.si.evil.example/x",
            "https://nyaa.si@evil.example/x",
            "ftp://nyaa.si/x",
            "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567",
        ] {
            assert!(!known(url), "{url}");
        }
    }

    #[test]
    fn hosts_are_lowercased_sorted_and_deduplicated() {
        let hosts = ["Nyaa.SI", " example.org ", "nyaa.si"].map(str::to_owned);
        assert_eq!(
            SourceHosts::parse(hosts.to_vec()).unwrap().0,
            ["example.org", "nyaa.si"]
        );
    }

    #[test]
    fn what_is_not_a_host_name_is_refused() {
        for host in [
            "https://nyaa.si",
            "nyaa.si/path",
            "nyaa.si:443",
            "",
            ".nyaa.si",
            "nyaa.si.",
            "-nyaa.si",
            "nyaa si",
        ] {
            assert!(
                SourceHosts::parse(vec![host.to_owned()]).is_err(),
                "{host:?}"
            );
        }
        assert!(SourceHosts::parse(vec!["a.example".to_owned(); 101]).is_err());
    }
}
