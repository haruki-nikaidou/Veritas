//! The HTTP clients the agent reaches the web with. A fetch reaches public
//! addresses only, by name, by IP literal and through redirects; the search
//! backend's own address may be private.

use connection::utils::webhook::is_public;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::redirect::Policy;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;
use url::{Host, Url};

/// The most redirects a fetch follows.
const MAX_REDIRECTS: usize = 5;

/// Whether `url` may be fetched: `http` or `https`, without a username or
/// password, on a host that is not `localhost` (or under it) or a
/// non-public IP literal. A name is checked again when it resolves.
pub fn check_public_url(url: &Url) -> Result<(), &'static str> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err("only http and https URLs can be fetched");
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("the URL must not carry a username or password");
    }
    let public = match url.host() {
        None => return Err("the URL has no host"),
        Some(Host::Ipv4(ip)) => is_public(IpAddr::V4(ip)),
        Some(Host::Ipv6(ip)) => is_public(IpAddr::V6(ip)),
        Some(Host::Domain(domain)) => {
            let domain = domain
                .strip_suffix('.')
                .unwrap_or(domain)
                .to_ascii_lowercase();
            !(domain == "localhost" || domain.ends_with(".localhost"))
        }
    };
    if public {
        Ok(())
    } else {
        Err("the URL points to a private address")
    }
}

/// Resolves names to their public addresses only, so a public name can't
/// lead a fetch into the private network.
pub struct PublicOnlyResolver;

impl Resolve for PublicOnlyResolver {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found = tokio::net::lookup_host((name.as_str(), 0)).await?;
            let public: Vec<_> = found.filter(|addr| is_public(addr.ip())).collect();
            if public.is_empty() {
                return Err("the host resolves to no public address".into());
            }
            let addrs: Addrs = Box::new(public.into_iter());
            Ok(addrs)
        })
    }
}

/// The client `web.fetch` uses: public addresses only, at most 5 redirects,
/// each to a URL [`check_public_url`] accepts, no proxy.
pub fn fetch_client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .no_proxy()
        .dns_resolver(Arc::new(PublicOnlyResolver))
        .timeout(Duration::from_secs(12))
        .connect_timeout(Duration::from_secs(5))
        .user_agent(concat!("Veritas-HomeAgent/", env!("CARGO_PKG_VERSION")))
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() >= MAX_REDIRECTS {
                attempt.error("too many redirects")
            } else if let Err(refused) = check_public_url(attempt.url()) {
                attempt.error(refused)
            } else {
                attempt.follow()
            }
        }))
        .build()
}

/// The client the search backend is asked with. SearXNG usually runs on the
/// LAN, so it may reach any address; it follows no redirect.
pub fn search_client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(10))
        .user_agent(concat!("Veritas-HomeAgent/", env!("CARGO_PKG_VERSION")))
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checked(url: &str) -> Result<(), &'static str> {
        check_public_url(&Url::parse(url).unwrap())
    }

    #[test]
    fn private_and_odd_urls_are_refused() {
        for url in [
            "http://127.0.0.1/",
            "http://[::1]/",
            "http://localhost/",
            "http://printer.localhost:631/",
            "http://192.168.1.10/",
            "ftp://example.com/",
            "https://user:pass@example.com/",
        ] {
            assert!(checked(url).is_err(), "{url}");
        }
    }

    #[test]
    fn public_urls_pass() {
        for url in ["https://example.com/a?b=c", "http://93.184.215.14/"] {
            assert_eq!(checked(url), Ok(()), "{url}");
        }
    }
}
