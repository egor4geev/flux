use crate::version::Version;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckError {
    /// No network, the server didn't answer, a timeout.
    Offline(String),
    /// The server answered with something unreadable or an error status.
    Server(String),
    /// The release is for a newer format of `latest.json`: update Flux from the release page.
    UnsupportedFormat { version: Option<Version> },
}
