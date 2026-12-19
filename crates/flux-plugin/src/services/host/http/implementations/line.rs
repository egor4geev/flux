use std::time::Duration;

use url::Url;

use crate::api::bindings::flux::plugin::http;
use crate::host::LogSignal;
use crate::log::{Level, PluginLog};
use crate::services::host::http::{Line, bytes, describe, matches_prefix, overrides};

/// What a hidden secret becomes in a log line.
const HIDDEN: &str = "•••";

impl Line {
    pub(in crate::services::host::http) fn of(request: &http::Request) -> Self {
        let parsed = Url::parse(request.url.trim());
        let via = parsed.as_ref().ok().and_then(|url| {
            overrides()
                .into_iter()
                .find(|(from, _)| matches_prefix(url.as_str(), from))
                .map(|(_, to)| to)
        });
        let url = match parsed {
            Ok(mut url) => {
                url.set_query(None);
                url.set_fragment(None);
                let _ = url.set_username("");
                let _ = url.set_password(None);
                url.to_string()
            }
            Err(_) => request.url.chars().take(200).collect(),
        };
        Line {
            method: request.method.trim().to_ascii_uppercase(),
            url,
            via,
        }
    }

    /// The line without the plugin's secrets: each one in the URL (as it is, or percent-encoded)
    /// becomes «•••». Secrets shorter than six characters stay: they would hide ordinary words.
    pub(in crate::services::host::http) fn hiding(mut self, secrets: &[String]) -> Self {
        for secret in secrets.iter().filter(|secret| secret.chars().count() >= 6) {
            self.url = self.url.replace(secret.as_str(), HIDDEN);
            let encoded: String = url::form_urlencoded::byte_serialize(secret.as_bytes()).collect();
            if encoded != *secret {
                self.url = self.url.replace(&encoded, HIDDEN);
            }
        }
        self
    }

    /// "GET https://api.example.com/v1/issues → 200 · 135 ms · 4.2 KB"; a stream that ended
    /// otherwise than by its end: "→ 200, cancelled · …".
    pub(in crate::services::host::http) fn write(
        &self,
        log: &PluginLog,
        signal: &LogSignal,
        status: Option<u16>,
        error: Option<&http::HttpError>,
        size: usize,
        time: Option<Duration>,
    ) {
        let mut parts = Vec::new();
        if let Some(status) = status {
            parts.push(status.to_string());
        }
        if let Some(error) = error {
            parts.push(describe(error));
        }
        let via = self
            .via
            .as_ref()
            .map(|via| format!(" (override: {via})"))
            .unwrap_or_default();
        let mut text = format!("{} {}{via} → {}", self.method, self.url, parts.join(", "));
        let failed = !matches!(error, None | Some(http::HttpError::Cancelled));
        let level = if failed || status.is_some_and(|status| status >= 400) {
            Level::Warn
        } else {
            Level::Info
        };
        if let Some(time) = time {
            text.push_str(&format!(" · {} ms", time.as_millis()));
        }
        if size > 0 {
            text.push_str(&format!(" · {}", bytes(size)));
        }
        log.write(level, &text);
        signal.logged();
    }
}
