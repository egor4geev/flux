//! A request checked against the permissions before it goes.

use std::time::Duration;

use ureq::http::{HeaderName, HeaderValue, Method};
use url::Url;

use crate::api::bindings::flux::plugin::http;
use crate::manifest::Permissions;
use crate::services::host::http::Prepared;
use crate::services::host::window::missing;

/// How long a request may take when the plugin doesn't say.
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// The longest a plugin may ask for.
const MAX_TIMEOUT: Duration = Duration::from_secs(600);

pub(in crate::services::host::http) fn prepare(
    request: http::Request,
    permissions: &Permissions,
) -> Result<Prepared, http::HttpError> {
    let invalid = |message: String| http::HttpError::Invalid(message);
    let url = parse_url(&request.url)?;
    check_host(&url, permissions)?;
    let method = Method::from_bytes(request.method.trim().to_ascii_uppercase().as_bytes())
        .map_err(|_| invalid(format!("Not a method: \"{}\"", request.method)))?;
    let headers = request
        .headers
        .iter()
        .map(|(name, value)| {
            let header = HeaderName::from_bytes(name.trim().as_bytes())
                .map_err(|_| invalid(format!("Not a header name: \"{name}\"")))?;
            let value = HeaderValue::from_str(value)
                .map_err(|_| invalid(format!("Not a value of the header {name}")))?;
            Ok((header, value))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let timeout = request
        .timeout_ms
        .map(|ms| Duration::from_millis(ms.into()))
        .filter(|timeout| !timeout.is_zero())
        .unwrap_or(DEFAULT_TIMEOUT)
        .min(MAX_TIMEOUT);
    Ok(Prepared {
        method,
        url,
        headers,
        body: request.body,
        timeout,
        follow: request.follow_redirects,
    })
}

pub(in crate::services::host::http) fn parse_url(text: &str) -> Result<Url, http::HttpError> {
    let url = Url::parse(text.trim())
        .map_err(|err| http::HttpError::Invalid(format!("Not a URL: \"{text}\" ({err})")))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(http::HttpError::Invalid(format!(
            "Only http and https URLs: \"{text}\""
        )));
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err(http::HttpError::Invalid(format!("No host in \"{text}\"")));
    }
    Ok(url)
}

/// The manifest's `network` permission for the URL's host.
pub(in crate::services::host::http) fn check_host(
    url: &Url,
    permissions: &Permissions,
) -> Result<(), http::HttpError> {
    let host = url.host_str().unwrap_or_default();
    if permissions.allows_host(host) {
        return Ok(());
    }
    let name = host.trim_start_matches('[').trim_end_matches(']');
    Err(http::HttpError::Denied(missing(
        &format!("send requests to {name}"),
        &format!("network = [\"{name}\"]"),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_checked() {
        let permissions = Permissions {
            network: vec!["api.example.com".into()],
            ..Default::default()
        };
        let check = |url: &str| parse_url(url).and_then(|url| check_host(&url, &permissions));
        assert!(check("https://api.example.com/x").is_ok());
        assert!(matches!(
            check("ftp://api.example.com/x"),
            Err(http::HttpError::Invalid(_))
        ));
        assert!(matches!(
            check("not a url"),
            Err(http::HttpError::Invalid(_))
        ));
        match check("https://example.com/") {
            Err(http::HttpError::Denied(text)) => {
                assert!(text.contains("network = [\"example.com\"]"), "{text}")
            }
            other => panic!("{other:?}"),
        }
    }
}
