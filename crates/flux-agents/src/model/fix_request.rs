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

pub use flux_base::api::Ask;
pub use flux_editor::diagnostics::Problem;
pub use implementations::requests::request;
pub use structs::code::Code;
pub use structs::request::Request;
