//! Versions and channels. Stable releases are tags `vX.Y.Z` on `main`, betas — `vX.Y.Z-beta.N` on
//! `pre-release` (a pre-release on GitHub). The Beta channel gets both: whichever is newer.

/// The enums, one per file.
mod enums {
    pub(super) mod channel;
}
/// The code: the channel's methods, this build's version and the order of versions.
mod implementations {
    mod channel;
    pub(super) mod version_order;
}

pub use enums::channel::Channel;
pub use implementations::version_order::{current_version, is_newer};
pub use semver::Version;
