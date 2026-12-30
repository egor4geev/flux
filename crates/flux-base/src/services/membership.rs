//! Offline profile storage and user-initiated activation.
mod structs {
    pub(super) mod client;
    pub(super) mod pending;
    pub(super) mod request_response;
    pub(super) mod verify_response;
}
mod implementations {
    mod client;
    pub(super) mod operations;
    #[cfg(test)]
    mod order_tests;
    mod pending;
    #[cfg(feature = "scenario")]
    mod scenario;
    mod storage;
    #[cfg(test)]
    mod tests;
    mod transport;
}
pub use implementations::operations::{confirm, current, init, request_code, unlink};
use structs::{
    client::Client, pending::Pending, request_response::RequestResponse,
    verify_response::VerifyResponse,
};
