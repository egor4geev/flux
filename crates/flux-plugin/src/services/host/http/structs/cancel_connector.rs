/// Wraps the TCP connection (under TLS): reads wait in slices of [`SLICE`] and give up once the
/// request is cancelled.
#[derive(Debug)]
pub(in crate::services::host::http) struct CancelConnector;
