//! Installing a downloaded update (macOS):
//!
//! 1. [`prepare`]: unpack the archive (`ditto -x -k`) next to it, check that it holds `Flux.app`
//!    of the manifest's version, and that its code signature is valid and satisfies the running
//!    app's designated requirement (`codesign --verify --deep --strict -R=<requirement>`): the same
//!    identifier and certificate — the Keychain keeps «Always Allow» of the plugin secrets an
//!    older Flux kept there, for the update to move them into its own store.
//! 2. [`schedule`]: after Flux quits, a helper (`/bin/sh` script, detached) waits for Flux's
//!    process to exit, moves the old bundle to the Trash, puts the new one in its place and opens
//!    it ([`relaunch`] arguments: the projects reopen as on any start).
//!
//! [`can_install`] says whether Flux can replace itself: it runs from a `.app` bundle whose folder
//! it can write to (`/Applications` for an admin user); otherwise the UI opens the release page.
//!
//! The helper logs every step to `~/Library/Logs/Flux/update.log`. `FLUX_UPDATE_NO_RELAUNCH=1` in
//! Flux's environment: the helper swaps the bundles but doesn't open the new one (tests).
//!
//! Windows (part 10.9) has the same steps for Flux's folder instead of a bundle: [`folder`].

/// The macOS bundle: whether Flux can replace itself, the new bundle's checks, the swap helper.
mod bundle;
pub mod folder;

pub use crate::api::CannotInstall;
pub use bundle::{
    Helper, Prepared, can_install, check_installable, current_bundle, designated_requirement,
    prepare, prepare_with_requirement, schedule, schedule_with,
};
