//! Services sent elsewhere for tests and development (`FLUX_PLUGIN_HTTP_OVERRIDES`).

#[cfg(test)]
use std::sync::Mutex;
use std::sync::OnceLock;

use url::Url;

// --- The client ---

/// The fake services of tests and UI scenarios: `FLUX_PLUGIN_HTTP_OVERRIDE` — comma-separated
/// `<prefix>=<replacement>` pairs (`https://api.tracker.yandex.net=http://127.0.0.1:8765`); a
/// request whose URL starts with a prefix goes to the replacement with the rest of the URL. Read
/// once, from the environment only (a plugin can't set it).
pub(in crate::services::host::http) fn overrides() -> Vec<(String, String)> {
    static FROM_ENV: OnceLock<Vec<(String, String)>> = OnceLock::new();
    #[allow(unused_mut)]
    let mut list = FROM_ENV
        .get_or_init(|| {
            parse_overrides(&std::env::var("FLUX_PLUGIN_HTTP_OVERRIDE").unwrap_or_default())
        })
        .clone();
    #[cfg(test)]
    list.extend(test_overrides().lock().unwrap().iter().cloned());
    list
}

/// More overrides for tests: the environment of a test run can't change safely.
#[cfg(test)]
pub(crate) fn test_overrides() -> &'static Mutex<Vec<(String, String)>> {
    static OVERRIDES: OnceLock<Mutex<Vec<(String, String)>>> = OnceLock::new();
    OVERRIDES.get_or_init(Default::default)
}

fn parse_overrides(text: &str) -> Vec<(String, String)> {
    text.split(',')
        .filter_map(|pair| {
            let (from, to) = pair.split_once('=')?;
            let from = from.trim().trim_end_matches('/');
            let to = to.trim().trim_end_matches('/');
            (!from.is_empty() && !to.is_empty()).then(|| (from.to_string(), to.to_string()))
        })
        .collect()
}

/// `url` starts with `prefix` at a boundary: "https://a.b" is a prefix of "https://a.b/x", not
/// of "https://a.bc".
pub(in crate::services::host::http) fn matches_prefix(url: &str, prefix: &str) -> bool {
    url.strip_prefix(prefix)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#', ':']))
}

/// Where a request really goes when an override covers its URL.
pub(in crate::services::host::http) fn overridden(url: &Url) -> Option<Url> {
    let text = url.as_str();
    overrides().into_iter().find_map(|(from, to)| {
        if !matches_prefix(text, &from) {
            return None;
        }
        Url::parse(&format!("{to}{}", &text[from.len()..])).ok()
    })
}

/// A redirect to a replacement's own address is a redirect to its prefix's: the permission check
/// sees the service the plugin asked for.
pub(in crate::services::host::http) fn original_location(location: &str) -> String {
    overrides()
        .into_iter()
        .find(|(_, to)| matches_prefix(location, to))
        .map(|(from, to)| format!("{from}{}", &location[to.len()..]))
        .unwrap_or_else(|| location.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::bindings::flux::plugin::http;
    use crate::host::http::Line;

    #[test]
    fn overrides_send_a_service_elsewhere() {
        assert_eq!(
            parse_overrides(" https://a.b/ = http://127.0.0.1:1 ,bad, =x"),
            vec![("https://a.b".to_string(), "http://127.0.0.1:1".to_string())]
        );
        assert!(matches_prefix("https://a.b/x", "https://a.b"));
        assert!(matches_prefix("https://a.b", "https://a.b"));
        assert!(!matches_prefix("https://a.bc/x", "https://a.b"));
        test_overrides()
            .lock()
            .unwrap()
            .push(("https://unit.flux.test".into(), "http://127.0.0.1:9".into()));
        let url = Url::parse("https://unit.flux.test/v3/x?q=1").unwrap();
        assert_eq!(
            overridden(&url).unwrap().as_str(),
            "http://127.0.0.1:9/v3/x?q=1"
        );
        assert!(overridden(&Url::parse("https://other.flux.test/").unwrap()).is_none());
        assert_eq!(
            original_location("http://127.0.0.1:9/next"),
            "https://unit.flux.test/next"
        );
        assert_eq!(original_location("/next"), "/next");
        assert_eq!(
            original_location("http://127.0.0.1:90/next"),
            "http://127.0.0.1:90/next"
        );
        let request = http::Request {
            method: "GET".into(),
            url: "https://unit.flux.test/v3/myself?x=1".into(),
            headers: Vec::new(),
            body: None,
            timeout_ms: None,
            follow_redirects: true,
        };
        let line = Line::of(&request);
        assert_eq!(line.url, "https://unit.flux.test/v3/myself");
        assert_eq!(line.via.as_deref(), Some("http://127.0.0.1:9"));
    }
}
