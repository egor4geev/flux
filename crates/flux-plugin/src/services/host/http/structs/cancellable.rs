use ureq::unversioned::transport::Transport;

#[derive(Debug)]
pub(in crate::services::host::http) struct Cancellable<T: Transport> {
    pub(in crate::services::host::http) inner: T,
}
