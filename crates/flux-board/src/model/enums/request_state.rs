use crate::model::structs::board_request::BoardRequest;

/// What the request at the head of the queue is doing.
pub(in crate::model) enum RequestState {
    /// The user has to decide.
    Asking(BoardRequest),
    /// The approved request with this page id is loading.
    Loading(u32),
}
