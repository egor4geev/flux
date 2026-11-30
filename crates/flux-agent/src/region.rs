//! Public IP country detection keyed by outbound network route.
//!
//! Multiple agents sharing the same route (e.g., system proxy or direct) share a single network
//! check; an agent configured with its own proxy checks its own route independently.

use std::time::Duration;

use serde_json::Value;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::config::ProxyConfig;

/// An outbound network route for country detection. Two agents with equal [`RouteKey`] share one
/// check.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RouteKey {
    /// Direct connection without a proxy.
    Direct,
    /// Traffic routed through this normalized proxy URL.
    Proxy(String),
}

impl RouteKey {
    /// Resolves an agent's [`ProxyConfig`] against an optional fallback proxy (e.g. from the
    /// CLI's own settings or Flux's process environment).
    pub fn resolve(config: &ProxyConfig, fallback: Option<String>) -> Self {
        match config {
            ProxyConfig::Direct => RouteKey::Direct,
            ProxyConfig::Custom(url) => {
                let url = url.trim();
                if url.is_empty() {
                    RouteKey::Direct
                } else {
                    RouteKey::Proxy(url.to_string())
                }
            }
            ProxyConfig::System => match fallback.filter(|value| !value.trim().is_empty()) {
                Some(url) => RouteKey::Proxy(url.trim().to_string()),
                None => RouteKey::Direct,
            },
        }
    }

    pub fn proxy_url(&self) -> Option<&str> {
        match self {
            RouteKey::Direct => None,
            RouteKey::Proxy(url) => Some(url.as_str()),
        }
    }
}

/// Where the network sees this route.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    /// ISO 3166-1 alpha-2, upper case: `"FI"`.
    pub country: String,
    /// Public IP address when reported by the service.
    pub ip: Option<String>,
}

struct Service {
    url: &'static str,
    parse: fn(&str) -> Option<Location>,
}

const SERVICES: [Service; 2] = [
    Service {
        url: "https://www.cloudflare.com/cdn-cgi/trace",
        parse: parse_trace,
    },
    Service {
        url: "https://api.country.is/",
        parse: parse_country_is,
    },
];

const CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(6);
const ANSWER_LIMIT: u64 = 16 * 1024;

const PROXY_KEYS: [&str; 6] = [
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
    "ALL_PROXY",
    "all_proxy",
];

/// Proxy URL from Flux's environment (`HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY`), if any.
pub fn system_proxy() -> Option<String> {
    PROXY_KEYS.iter().find_map(|key| {
        std::env::var(key)
            .ok()
            .filter(|value| !value.trim().is_empty())
    })
}

/// Detects the public IP country for `route` by querying neutral services in turn.
/// Blocks: run on a background thread.
pub fn detect(route: &RouteKey) -> Result<Location, String> {
    let agent = http_agent(route.proxy_url())?;
    let mut errors = Vec::new();
    for service in &SERVICES {
        match ask(&agent, service) {
            Ok(location) => return Ok(location),
            Err(err) => errors.push(err),
        }
    }
    Err(errors.join("; "))
}

fn http_agent(proxy: Option<&str>) -> Result<ureq::Agent, String> {
    let proxy = match proxy {
        Some(proxy) => {
            Some(ureq::Proxy::new(proxy).map_err(|err| format!("proxy {proxy}: {err}"))?)
        }
        None => None,
    };
    Ok(ureq::Agent::config_builder()
        .user_agent("Flux")
        .http_status_as_error(false)
        .proxy(proxy)
        .max_idle_connections(0)
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_global(Some(ANSWER_TIMEOUT))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::Rustls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into())
}

fn ask(agent: &ureq::Agent, service: &Service) -> Result<Location, String> {
    let host = host(service.url);
    let mut response = agent
        .get(service.url)
        .call()
        .map_err(|err| format!("{host}: {err}"))?;
    if response.status() != 200 {
        return Err(format!("{host}: HTTP {}", response.status().as_u16()));
    }
    let text = response
        .body_mut()
        .with_config()
        .limit(ANSWER_LIMIT)
        .read_to_string()
        .map_err(|err| format!("{host}: {err}"))?;
    (service.parse)(&text).ok_or_else(|| format!("{host}: no country in the answer"))
}

fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split('/').next().unwrap_or(rest)
}

/// Parses Cloudflare's `cdn-cgi/trace` response (`ip=...`, `loc=FI`).
pub fn parse_trace(text: &str) -> Option<Location> {
    let mut country = None;
    let mut ip = None;
    for line in text.lines() {
        match line.split_once('=') {
            Some(("loc", value)) => country = normalize(value),
            Some(("ip", value)) if !value.trim().is_empty() => ip = Some(value.trim().to_string()),
            _ => {}
        }
    }
    Some(Location {
        country: country?,
        ip,
    })
}

/// Parses `api.country.is` JSON (`{"ip":"...","country":"FI"}`).
pub fn parse_country_is(text: &str) -> Option<Location> {
    let value: Value = serde_json::from_str(text).ok()?;
    Some(Location {
        country: normalize(value["country"].as_str()?)?,
        ip: value["ip"].as_str().map(str::to_string),
    })
}

/// Normalizes a two-letter ISO country code (`"fi"` -> `Some("FI")`), excluding `"XX"`.
pub fn normalize(code: &str) -> Option<String> {
    let code = code.trim().to_ascii_uppercase();
    let letters = code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_uppercase());
    (letters && code != "XX").then_some(code)
}

/// Parses a comma/semicolon/whitespace-separated country code list into unique normalized codes.
pub fn parse_codes(text: &str) -> Vec<String> {
    let mut codes = Vec::new();
    for code in words(text).filter_map(normalize) {
        if !codes.contains(&code) {
            codes.push(code);
        }
    }
    codes
}

/// Returns tokens from `text` that are not valid ISO country codes.
pub fn invalid_codes(text: &str) -> Vec<String> {
    words(text)
        .filter(|word| normalize(word).is_none())
        .map(str::to_string)
        .collect()
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .filter(|word| !word.is_empty())
}

/// Converts a two-letter country code to its Unicode flag emoji (`"FI"` -> `"🇫🇮"`).
pub fn flag(code: &str) -> String {
    let Some(code) = normalize(code) else {
        return String::new();
    };
    code.bytes()
        .filter_map(|letter| char::from_u32(0x1F1E6 + u32::from(letter - b'A')))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_resolution_respects_proxy_config() {
        assert_eq!(
            RouteKey::resolve(&ProxyConfig::Direct, Some("http://sys:8080".into())),
            RouteKey::Direct
        );
        assert_eq!(
            RouteKey::resolve(&ProxyConfig::System, Some("http://sys:8080".into())),
            RouteKey::Proxy("http://sys:8080".into())
        );
        assert_eq!(
            RouteKey::resolve(
                &ProxyConfig::Custom("socks5://127.0.0.1:1080".into()),
                Some("http://sys:8080".into())
            ),
            RouteKey::Proxy("socks5://127.0.0.1:1080".into())
        );
    }

    #[test]
    fn trace_and_flags_parse() {
        let trace = "ip=203.0.113.7\nloc=FI\n";
        assert_eq!(
            parse_trace(trace),
            Some(Location {
                country: "FI".into(),
                ip: Some("203.0.113.7".into()),
            })
        );
        assert_eq!(flag("FI"), "🇫🇮");
        assert_eq!(parse_codes("ru, by; ru"), ["RU", "BY"]);
    }
}
