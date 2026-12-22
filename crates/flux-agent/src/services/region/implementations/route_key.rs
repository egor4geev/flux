use crate::config::ProxyConfig;
use crate::services::region::RouteKey;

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
}
