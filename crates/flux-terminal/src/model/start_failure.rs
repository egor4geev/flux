//! Why a terminal didn't start, in words the user can act on.

/// The enums, one per file.
mod enums {
    pub(super) mod start_failure;
}
/// The methods and trait impls of the reason.
mod implementations {
    mod start_failure;
}

pub(crate) use enums::start_failure::StartFailure;
