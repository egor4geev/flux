/// Why an operation with a server failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GitFailure {
    /// The server refused this computer's SSH key.
    KeyRefused,
    /// The server's own key isn't known here, or it has changed.
    HostUnknown,
    /// HTTPS: no name and password (or token), or wrong ones.
    LoginRefused,
    /// The server let us in, and doesn't let us do this.
    Forbidden,
    /// There is no such repository at the address.
    NoRepository,
    /// The server didn't answer: no network, a wrong name, a closed port.
    NoConnection,
    /// The branch can't simply move forward: it has commits of its own.
    Diverged,
    /// Anything else.
    Other,
}
