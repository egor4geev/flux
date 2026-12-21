//! The "fix problems" requests of the editor (`agents::actions`): a problem as a request names it,
//! the ready requests of the menus, the code a request is about, and the request's text and title.

/// The structs, one per file.
mod structs {
    pub(super) mod code;
    pub(super) mod request;
}
/// The code: the types' methods (named as their files) and the requests.
mod implementations {
    pub(super) mod code;
    pub(super) mod requests;
}

pub(crate) use crate::base::api::Ask;
pub(crate) use crate::editor::diagnostics::Problem;
pub(crate) use implementations::requests::request;
pub(crate) use structs::code::Code;
pub(crate) use structs::request::Request;
