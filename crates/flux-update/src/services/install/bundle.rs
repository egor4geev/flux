//! Installing an update on macOS, where Flux is a bundle (`Flux.app`): whether Flux can replace
//! itself, unpacking and checking the new bundle, the helper that swaps it after Flux quits. The
//! entry points hand Windows over to [`folder`](crate::install::folder).

/// The structs, one per file.
mod structs {
    pub(super) mod helper;
    pub(super) mod prepared;
}
/// The code: the helper's settings, whether Flux can replace itself, unpacking and checking the new
/// bundle, scheduling the swap after quitting.
mod implementations {
    pub(super) mod bundle_preparation;
    mod helper;
    pub(super) mod installability;
    pub(super) mod swap_scheduling;
}

pub(in crate::services::install) use implementations::bundle_preparation::run;
pub use implementations::bundle_preparation::{
    designated_requirement, prepare, prepare_with_requirement,
};
pub use implementations::installability::{can_install, check_installable, current_bundle};
pub use implementations::swap_scheduling::{schedule, schedule_with};
pub use structs::helper::Helper;
pub use structs::prepared::Prepared;
