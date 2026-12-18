//! `latest.json`: an asset of every release, written by CI (`flux-release manifest`).
//!
//! ```json
//! {
//!   "format": 1,
//!   "version": "0.1.0",
//!   "channel": "stable",
//!   "date": "2026-10-20",
//!   "notes": "Markdown of the release notes",
//!   "notes_url": "https://github.com/egor4geev/flux/releases/tag/v0.1.0",
//!   "platforms": {
//!     "macos-aarch64": {
//!       "url": "https://github.com/…/Flux-0.1.0-macos-aarch64.zip",
//!       "size": 31457280,
//!       "sha256": "hex",
//!       "signature": "base64 of the Ed25519 signature of the archive's bytes",
//!       "installer": "https://github.com/…/Flux-0.1.0-macos-aarch64.dmg"
//!     },
//!     "macos-x86_64": { … }
//!   }
//! }
//! ```
//!
//! Unknown keys are ignored: a newer CI may add some. `format` grows only when an older Flux
//! couldn't read the file anymore.

/// The structs, one per file.
mod structs {
    pub(super) mod platform;
    pub(super) mod release_manifest;
}
/// The code: the manifest's methods and format, its head read alone, this build's platform key.
mod implementations {
    pub(super) mod format_probe;
    pub(super) mod release_manifest;
    pub(super) mod this_platform;
}

pub(crate) use implementations::format_probe::head;
#[cfg(test)]
pub(crate) use implementations::release_manifest::tests;
pub use implementations::release_manifest::{ASSET, FORMAT};
pub use implementations::this_platform::platform_key;
pub use structs::platform::Platform;
pub use structs::release_manifest::Manifest;
