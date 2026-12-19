//! Updates over the air (part 10.8): Flux reads the newest release of its channel from GitHub
//! Releases, downloads the archive for its platform, checks its SHA-256 and Ed25519 signature,
//! unpacks it next to the cache and, after Flux quits, a small helper swaps `Flux.app` and starts
//! the new version ([[ADR-040 Updates over the Air]] in the wiki).
//!
//! - [`manifest`] — `latest.json`, the release's description (CI writes it with `flux-release`);
//! - [`version`] — versions and channels (Stable: `vX.Y.Z` on `main`, Beta: `vX.Y.Z-beta.N` on
//!   `pre-release`);
//! - [`check`] — the newest release of a channel;
//! - [`download`] — the archive with progress and cancel, its checksum and signature;
//! - [`signing`] — Ed25519 keys and signatures (CI's `flux-release` and the checks here);
//! - [`install`] — unpacking, the new bundle's code signature, the swap after quitting.
//!
//! Blocking calls (network, files, `ditto`, `codesign`): call them off the UI thread.

/// Contracts: the release a check finds and why Flux can't install it itself.
mod api;
/// Data and decisions without I/O: the manifest, versions and channels, signatures, the repository.
mod model {
    pub mod manifest;
    pub mod repository;
    pub mod signing;
    pub mod version;
}
/// The outside world: the check and the download over the network, the install on disk.
mod services {
    pub mod check;
    pub mod download;
    pub(crate) mod http;
    pub mod install;
}

pub use api::Release;
pub use model::manifest::{Manifest, Platform, platform_key};
pub use model::repository::{PUBLIC_KEY, REPOSITORY, release_page};
pub use model::version::{Channel, Version, current_version, is_newer};
pub use model::{manifest, signing, version};
pub use services::check::{CheckError, latest};
pub(crate) use services::http;
pub use services::{check, download, install};
