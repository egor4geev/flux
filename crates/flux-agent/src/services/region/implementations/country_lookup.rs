//! The network check: asks the country services through the route's proxy.

use std::time::Duration;

use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::services::region::{Location, RouteKey, Service, parse_country_is, parse_trace};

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
