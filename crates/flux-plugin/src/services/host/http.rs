//! `http`: requests to web services, as the manifest's `network` permission allows (each request
//! and each redirect goes only to the hosts it lists). `fetch` waits on the plugin's thread (the
//! wait doesn't count toward its time limit); `start` runs on a thread of its own and posts
//! `http-response`, `http-body` and `http-done` events into the plugin's queue. Every request is a
//! line in the plugin's log: the method, the URL without its query, the status, the time and the
//! size — never headers or bodies, they carry tokens. The plugin's requests are cancelled when it
//! stops ([`Requests`]).
//!
//! The client is ureq: synchronous, TLS by rustls, certificates checked by the system's verifier
//! (Security.framework on macOS: a company's root certificates work). Redirects are followed here,
//! hop by hop, so that each one goes through the permission check; credentials don't follow a
//! redirect to another host. A cancel reaches a blocked read within [`SLICE`]: the connection is
//! read in slices that look at the request's cancel flag ([`Cancellable`]).
//!
//! Tests and UI scenarios send a plugin's requests to a fake service: `FLUX_PLUGIN_HTTP_OVERRIDE`
//! ([`overridden`]). The plugin and the permission check see the URL it asked for.
//!
//! A request's line in the plugin's log has no query, and none of the plugin's secrets
//! ([`Line::hiding`]): some services want a token in the URL's path (a Telegram bot's
//! `…/bot<token>/getUpdates`).

/// The enums, one per file.
mod enums {
    pub(super) mod failure;
}
/// The structs, one per file.
mod structs {
    pub(super) mod cancel_connector;
    pub(super) mod cancellable;
    pub(super) mod line;
    pub(super) mod prepared;
    pub(super) mod requests;
    pub(super) mod stream;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod cancel_connector;
    pub(super) mod cancellable;
    pub(super) mod cancellation;
    pub(super) mod failure;
    pub(super) mod failures;
    pub(super) mod http_host;
    pub(super) mod line;
    pub(super) mod log_lines;
    pub(super) mod request_checks;
    pub(super) mod request_sending;
    pub(super) mod requests;
    pub(super) mod service_overrides;
    pub(super) mod stream;
}

#[cfg(test)]
pub(crate) use implementations::service_overrides::test_overrides;
pub(crate) use structs::requests::Requests;

use enums::failure::Failure;
use implementations::cancellation::{cancelled, cancelled_error, new_agent, with_cancel};
use implementations::failures::failure;
use implementations::log_lines::{bytes, describe, secret_values};
use implementations::request_checks::{check_host, parse_url, prepare};
use implementations::request_sending::{call, header_list};
use implementations::service_overrides::{
    matches_prefix, original_location, overridden, overrides,
};
use structs::cancel_connector::CancelConnector;
use structs::cancellable::Cancellable;
use structs::line::Line;
use structs::prepared::Prepared;
use structs::stream::Stream;
