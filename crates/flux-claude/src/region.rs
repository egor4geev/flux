//! Claude-specific proxy lookup (`~/.claude/settings.json`) and shared country detection
//! re-exported from [`flux_agent::region`].

use std::path::{Path, PathBuf};

use serde_json::Value;

pub use flux_agent::region::{
    Location, RouteKey, flag, invalid_codes, normalize, parse_codes, parse_country_is, parse_trace,
};

/// The proxy variables `claude` reads, in its order.
const PROXY_KEYS: [&str; 4] = ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy"];

/// Detects the public IP country through `proxy` (convenience wrapper over [`flux_agent::region::detect`]).
pub fn detect(proxy: Option<&str>) -> Result<Location, String> {
    let route = match proxy.filter(|value| !value.trim().is_empty()) {
        Some(url) => RouteKey::Proxy(url.trim().to_string()),
        None => RouteKey::Direct,
    };
    flux_agent::region::detect(&route)
}

/// The proxy the CLI's requests go through: the `env` of its user settings
/// (`$CLAUDE_CONFIG_DIR/settings.json`, `~/.claude/settings.json`), then the environment Flux gives
/// it; `None` — straight.
pub fn claude_proxy() -> Option<String> {
    let settings = settings_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .unwrap_or(Value::Null);
    proxy_from(&settings, |key| std::env::var(key).ok())
}

/// [`claude_proxy`] from the settings' JSON and an environment.
fn proxy_from(settings: &Value, env: impl Fn(&str) -> Option<String>) -> Option<String> {
    let set = |value: Option<String>| value.filter(|value| !value.trim().is_empty());
    PROXY_KEYS
        .iter()
        .find_map(|key| set(settings["env"][key].as_str().map(str::to_string)))
        .or_else(|| PROXY_KEYS.iter().find_map(|key| set(env(key))))
}

fn settings_path() -> Option<PathBuf> {
    let dir = std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            flux_platform::paths::home()
                .map(std::ffi::OsString::from)
                .map(|home| Path::new(&home).join(".claude"))
        })?;
    Some(dir.join("settings.json"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_trace_gives_the_country_and_the_address() {
        let trace = "fl=123f45\nh=www.cloudflare.com\nip=203.0.113.7\nts=1761650000.1\n\
                     visit_scheme=https\nuag=Flux\ncolo=ARN\nhttp=http/2\nloc=FI\ntls=TLSv1.3\n";
        assert_eq!(
            parse_trace(trace),
            Some(Location {
                country: "FI".into(),
                ip: Some("203.0.113.7".into()),
            })
        );
        assert_eq!(parse_trace("ip=1.2.3.4\nloc=XX\n"), None);
        assert_eq!(parse_trace("ip=1.2.3.4\nloc=T1\n"), None);
        assert_eq!(parse_trace("<html>blocked</html>"), None);
    }

    #[test]
    fn country_is_answers_in_json() {
        assert_eq!(
            parse_country_is(r#"{"ip":"203.0.113.7","country":"ru"}"#),
            Some(Location {
                country: "RU".into(),
                ip: Some("203.0.113.7".into()),
            })
        );
        assert_eq!(parse_country_is(r#"{"error":"rate limited"}"#), None);
        assert_eq!(parse_country_is("not json"), None);
    }

    #[test]
    fn typed_lists_become_codes() {
        assert_eq!(parse_codes("ru, by;cn  RU"), ["RU", "BY", "CN"]);
        assert_eq!(parse_codes(""), Vec::<String>::new());
        assert_eq!(invalid_codes("ru, Russia, b1, by"), ["Russia", "b1"]);
    }

    #[test]
    fn flags_are_regional_indicators() {
        assert_eq!(flag("FI"), "🇫🇮");
        assert_eq!(flag("ru"), "🇷🇺");
        assert_eq!(flag("XX"), "");
        assert_eq!(flag("Finland"), "");
    }

    #[test]
    fn the_proxy_comes_from_claude_settings_first() {
        let env = |key: &str| (key == "HTTP_PROXY").then(|| "http://env:3128".to_string());
        let settings = json!({ "env": { "https_proxy": "http://settings:8080" } });
        assert_eq!(
            proxy_from(&settings, env),
            Some("http://settings:8080".into())
        );
        assert_eq!(proxy_from(&json!({}), env), Some("http://env:3128".into()));
        assert_eq!(
            proxy_from(&json!({ "env": { "HTTPS_PROXY": " " } }), |_| None),
            None
        );
    }

    #[test]
    #[ignore = "asks the network"]
    fn live_detect() {
        let started = std::time::Instant::now();
        let location = detect(claude_proxy().as_deref());
        println!("{location:?} in {:?}", started.elapsed());
        assert!(location.is_ok());
    }
}
