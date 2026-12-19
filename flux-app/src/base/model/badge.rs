//! Counts that bump (Motion, 2026-10-29): the bell's unread count, the launchpad's badges, the
//! branch's ↑/↓ in the title bar. When a count grows, its number starts [`BUMP`](crate::base::model::badge::implementations::count_bump::BUMP) larger and
//! springs back ([`motion::BOUNCE`](crate::base::motion::BOUNCE)) — a glance tells something came. A count that shrinks or
//! stays only changes its digits; the first frame takes the count as it is.
//!
//! [`Bump`] keeps the count of a view that is drawn anyway (the bell, whose icon wobbles with
//! it); [`bump`] wraps an element and keeps it in the element's state, keyed by its id. A count
//! that hides at zero keeps its wrapper drawn (an empty element), so its coming back bumps.

/// The structs, one per file.
mod structs {
    pub(super) mod bump;
    pub(super) mod bumped;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod bump;
    pub(super) mod bumped;
    pub(super) mod count_bump;
}

pub use implementations::count_bump::bump;
pub use implementations::count_bump::bump_style;
pub use implementations::count_bump::progress;
pub use structs::bump::Bump;
pub use structs::bumped::Bumped;
