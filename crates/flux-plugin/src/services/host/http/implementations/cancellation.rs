//! The HTTP agent whose transport gives up when the instance is stopped.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::unversioned::resolver::DefaultResolver;
use ureq::unversioned::transport::{
    ConnectProxyConnector, Connector, RustlsConnector, TcpConnector,
};

use crate::services::host::http::CancelConnector;

/// A client of one plugin: redirects are followed by [`call`], statuses are responses, any
/// method goes (WebDAV's PROPFIND), the system's certificates, connections read in slices
/// ([`Cancellable`]).
pub(in crate::services::host::http) fn new_agent() -> Agent {
    let config = Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .save_redirect_history(false)
        .allow_non_standard_methods(true)
        .user_agent(format!("Flux/{}", env!("CARGO_PKG_VERSION")))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::Rustls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build();
    let connector =
        ().chain(ConnectProxyConnector::default())
            .chain(TcpConnector::default())
            .chain(CancelConnector)
            .chain(RustlsConnector::default());
    Agent::with_parts(config, connector, DefaultResolver::default())
}

thread_local! {
    /// The cancel flag of the request this thread makes.
    static CANCEL: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}

/// Runs `f` with `cancel` as the flag the connections of this thread look at.
pub(in crate::services::host::http) fn with_cancel<T>(
    cancel: Arc<AtomicBool>,
    f: impl FnOnce() -> T,
) -> T {
    CANCEL.with(|flag| *flag.borrow_mut() = Some(cancel));
    let result = f();
    CANCEL.with(|flag| *flag.borrow_mut() = None);
    result
}

pub(in crate::services::host::http) fn cancelled() -> bool {
    CANCEL.with(|flag| {
        flag.borrow()
            .as_ref()
            .is_some_and(|cancel| cancel.load(Ordering::Relaxed))
    })
}

/// Never `Interrupted`: rustls (`complete_io`) and std (`read_to_end`) retry that kind at once,
/// so a cancelled read spun on a core for good; ureq ends a body quietly on `ConnectionAborted`.
pub(in crate::services::host::http) fn cancelled_error() -> ureq::Error {
    ureq::Error::Io(std::io::Error::other("cancelled"))
}
