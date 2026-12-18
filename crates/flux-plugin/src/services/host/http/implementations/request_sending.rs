//! Sending a request and reading its response, with redirects and limits.

use std::time::{Duration, Instant};

use ureq::http::{Method, Request, Response};
use ureq::{Agent, Body, RequestExt};

use crate::api::bindings::flux::plugin::http;
use crate::manifest::Permissions;
use crate::services::host::http::{
    Failure, Prepared, check_host, original_location, overridden, parse_url,
};

/// Redirects followed for one request.
const MAX_REDIRECTS: u32 = 10;

/// Makes the request, following its redirects (each one checked against the manifest): the last
/// response, with its body not read yet, and the number of redirects. `streaming` — the body may
/// take any time (`start`): the deadline holds until the response's head comes.
pub(in crate::services::host::http) fn call(
    agent: &Agent,
    mut hop: Prepared,
    permissions: &Permissions,
    deadline: Instant,
    streaming: bool,
) -> Result<(Response<Body>, u32), Failure> {
    let mut redirects = 0;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Failure::Api(http::HttpError::TimedOut));
        }
        let response = send(agent, &hop, left, streaming).map_err(Failure::Ureq)?;
        let status = response.status().as_u16();
        let location = response
            .headers()
            .get("location")
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);
        let (true, Some(location), 301 | 302 | 303 | 307 | 308) = (hop.follow, location, status)
        else {
            return Ok((response, redirects));
        };
        // The redirect's own body goes with the response.
        drop(response);
        redirects += 1;
        if redirects > MAX_REDIRECTS {
            return Err(Failure::Api(http::HttpError::Invalid(format!(
                "More than {MAX_REDIRECTS} redirects"
            ))));
        }
        // A fake service's own address in a redirect stands for the service's.
        let location = original_location(&location);
        let next = hop.url.join(&location).map_err(|err| {
            Failure::Api(http::HttpError::Invalid(format!(
                "Not a URL to redirect to: \"{location}\" ({err})"
            )))
        })?;
        let next = parse_url(next.as_str())?;
        check_host(&next, permissions)?;
        // 303, and 301 / 302 after a POST, become a GET without a body, as browsers do.
        if status == 303 || (matches!(status, 301 | 302) && hop.method == Method::POST) {
            if hop.method != Method::HEAD {
                hop.method = Method::GET;
            }
            hop.body = None;
            hop.headers.retain(|(name, _)| {
                !matches!(
                    name.as_str(),
                    "content-type" | "content-length" | "content-encoding"
                )
            });
        }
        // Credentials stay with the host they were meant for.
        let same_origin = next.scheme() == hop.url.scheme()
            && next.host_str() == hop.url.host_str()
            && next.port_or_known_default() == hop.url.port_or_known_default();
        if !same_origin {
            hop.headers.retain(|(name, _)| {
                !matches!(
                    name.as_str(),
                    "authorization" | "cookie" | "proxy-authorization"
                )
            });
        }
        hop.url = next;
    }
}

/// One hop: the request as it is, redirects not followed.
fn send(
    agent: &Agent,
    hop: &Prepared,
    left: Duration,
    streaming: bool,
) -> Result<Response<Body>, ureq::Error> {
    let target = overridden(&hop.url);
    let mut builder = Request::builder()
        .method(hop.method.clone())
        .uri(target.as_ref().unwrap_or(&hop.url).as_str());
    for (name, value) in &hop.headers {
        builder = builder.header(name, value);
    }
    let connect = left.min(Duration::from_secs(15));
    match &hop.body {
        Some(body) => {
            let request = builder.body(body.clone())?;
            let config = request
                .with_agent(agent)
                .configure()
                .timeout_connect(Some(connect));
            if streaming {
                config
                    .timeout_send_request(Some(left))
                    .timeout_send_body(Some(left))
                    .timeout_recv_response(Some(left))
                    .run()
            } else {
                config.timeout_global(Some(left)).run()
            }
        }
        None => {
            let request = builder.body(())?;
            let config = request
                .with_agent(agent)
                .configure()
                .timeout_connect(Some(connect));
            if streaming {
                config
                    .timeout_send_request(Some(left))
                    .timeout_recv_response(Some(left))
                    .run()
            } else {
                config.timeout_global(Some(left)).run()
            }
        }
    }
}

pub(in crate::services::host::http) fn header_list(
    headers: &ureq::http::HeaderMap,
) -> Vec<(String, String)> {
    headers
        .iter()
        .map(|(name, value)| {
            (
                name.as_str().to_string(),
                String::from_utf8_lossy(value.as_bytes()).into_owned(),
            )
        })
        .collect()
}
