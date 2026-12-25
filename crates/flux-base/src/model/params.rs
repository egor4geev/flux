//! Settings as the interface shows them (release 0.10.0): what a parameter is called and does, how it is
//! changed, what it is now and out of the box. The pages of Settings, the search over them, the list of
//! the changed ones and the way back to the defaults are all built from [`Param`]s, so a parameter is
//! described once, where its page is.
//!
//! A [`Param`] is a snapshot: a page makes its list anew from the settings each time it is drawn or
//! searched, and leaves out the parameters that make no sense now. The values are JSON, as in
//! `settings.json`; [`Param::set`] hands the new one to the page's own code, which knows what to save and
//! what to redraw.
//!
//! What a page has besides — an account, a memory report, "Check Now" — is an [`Extra`]: the search finds
//! it and leads to its place.

/// The enums, one per file.
mod enums {
    pub(super) mod control;
}
/// The structs, one per file.
mod structs {
    pub(super) mod choice;
    pub(super) mod extra;
    pub(super) mod param;
    pub(super) mod query;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod choice;
    pub(super) mod control;
    pub(super) mod extra;
    pub(super) mod param;
    pub(super) mod query;
    pub(super) mod values;
}

pub use enums::control::Control;
pub use implementations::values::same;
pub use structs::choice::Choice;
pub use structs::extra::Extra;
pub use structs::param::Param;
pub use structs::query::Query;
