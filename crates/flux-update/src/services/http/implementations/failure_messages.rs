use crate::services::http::Failure;

/// GitHub's limit of requests in words: `reset` — when it lifts (Unix seconds), `retry_after` —
/// in how many seconds.
pub(in crate::services::http) fn rate_limited(
    reset: Option<u64>,
    retry_after: Option<u64>,
) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or(0);
    let wait = retry_after.or_else(|| reset.map(|reset| reset.saturating_sub(now)));
    match wait {
        Some(seconds) => format!(
            "GitHub's limit of requests from this address is reached; try again in {} min",
            seconds.div_ceil(60).max(1)
        ),
        None => "GitHub's limit of requests from this address is reached; try again later".into(),
    }
}

/// A failed request in plain words.
pub(in crate::services::http) fn describe(url: &str, err: ureq::Error) -> Failure {
    let offline = matches!(
        err,
        ureq::Error::HostNotFound
            | ureq::Error::Timeout(_)
            | ureq::Error::ConnectionFailed
            | ureq::Error::Io(_)
    );
    let message = match err {
        ureq::Error::StatusCode(status) => format!("{url}: the server answered {status}"),
        ureq::Error::HostNotFound => format!("{url}: the server wasn't found (offline?)"),
        ureq::Error::Timeout(_) => format!("{url}: timed out"),
        ureq::Error::BodyExceedsLimit(_) => format!("{url}: too large"),
        other => format!("{url}: {other}"),
    };
    Failure { offline, message }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_in_words() {
        assert!(rate_limited(None, Some(30)).contains("1 min"));
        assert!(rate_limited(None, Some(600)).contains("10 min"));
        assert!(rate_limited(None, None).contains("later"));
    }
}
