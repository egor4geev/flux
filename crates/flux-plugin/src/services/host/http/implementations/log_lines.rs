//! What a request looks like in the plugin's log: no query, no secrets, sizes in words.

use crate::api::bindings::flux::plugin::http;

/// The plugin's secrets, which its log lines hide.
pub(in crate::services::host::http) fn secret_values(plugin: &str) -> Vec<String> {
    crate::secrets::values(&crate::secrets::service(plugin))
}

pub(in crate::services::host::http) fn describe(err: &http::HttpError) -> String {
    match err {
        http::HttpError::Denied(text) => format!("denied: {text}"),
        http::HttpError::Invalid(text) => format!("invalid: {text}"),
        http::HttpError::Connection(text) => format!("failed: {text}"),
        http::HttpError::TimedOut => "timed out".into(),
        http::HttpError::Cancelled => "cancelled".into(),
        http::HttpError::TooLarge => "too large".into(),
    }
}

/// "512 B", "4.2 KB", "1.5 MB".
pub(in crate::services::host::http) fn bytes(size: usize) -> String {
    match size {
        0..1024 => format!("{size} B"),
        1024..1_048_576 => format!("{:.1} KB", size as f64 / 1024.),
        _ => format!("{:.1} MB", size as f64 / 1_048_576.),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::http::Line;

    #[test]
    fn log_lines_have_no_query() {
        let request = http::Request {
            method: "get".into(),
            url: "https://user:secret@api.example.com/v1/issues?token=abc#top".into(),
            headers: Vec::new(),
            body: None,
            timeout_ms: None,
            follow_redirects: true,
        };
        let line = Line::of(&request);
        assert_eq!(line.method, "GET");
        assert_eq!(line.url, "https://api.example.com/v1/issues");
    }

    #[test]
    fn log_lines_hide_the_plugins_secrets() {
        let request = http::Request {
            method: "POST".into(),
            url: "https://api.telegram.org/bot7000000001:AAH-secret_token/getUpdates".into(),
            headers: Vec::new(),
            body: None,
            timeout_ms: None,
            follow_redirects: true,
        };
        let secrets = ["7000000001:AAH-secret_token".to_string(), "abc".to_string()];
        let line = Line::of(&request).hiding(&secrets);
        assert_eq!(line.url, "https://api.telegram.org/bot•••/getUpdates");
        let short = Line::of(&request).hiding(&["bot".to_string()]);
        assert!(short.url.contains("/bot7000000001"), "short secrets stay");
    }

    #[test]
    fn sizes() {
        assert_eq!(bytes(512), "512 B");
        assert_eq!(bytes(4300), "4.2 KB");
        assert_eq!(bytes(3 << 20), "3.0 MB");
    }
}
