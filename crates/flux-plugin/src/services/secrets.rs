//! The plugins' secrets (`secrets` interface, Settings' secret fields): tokens and passwords, which
//! Flux keeps itself, encrypted, in a file only the user can read — `secrets.bin` beside the
//! plugins ([`crate::paths::secrets_dir`]), with its key in `secrets.key`. A plugin reads and
//! writes its own, under its service ([`service`]); all of them go when it is uninstalled
//! ([`crate::install::uninstall`]).
//!
//! `secrets.bin`: [`HEADER`] (`FLUXSEC` and the format's version), a random nonce, new at every
//! write, then the JSON of every plugin's secrets (by service, then account) sealed with
//! ChaCha20-Poly1305, the header as associated data. A write goes to a new file renamed over the
//! old one; two Flux processes at once (the everyday one and a build being tried) take turns by a
//! lock on `secrets.lock`. What was read stays in memory until the file changes. A file that can't
//! be read (another key, damaged) is never written over: it is put aside as
//! `secrets.bin.unreadable-<unix time>`, and the secrets start empty — the plugins look signed out.
//!
//! Flux kept them in the macOS keychain before 0.3.0, which moved them here once. Since 0.3.1 Flux
//! never touches the keychain: macOS asked for the keychain's password to let Flux read and remove
//! its old items. A secret left there stays there; its plugin signs in again.
//!
//! `FLUX_PLUGIN_SECRETS_FILE=<file>` keeps them in a plain JSON file instead (tests, scenarios).

/// The enums, one per file.
mod enums {
    pub(super) mod place;
    pub(super) mod unreadable;
}
/// The structs, one per file.
mod structs {
    pub(super) mod cached;
    pub(super) mod stamp;
    pub(super) mod state;
    pub(super) mod store;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod place;
    pub(super) mod plain_file;
    pub(super) mod secret_access;
    pub(super) mod stamp;
    pub(super) mod store;
}

pub use implementations::secret_access::delete;
pub use implementations::secret_access::delete_all;
pub use implementations::secret_access::get;
pub use implementations::secret_access::service;
pub use implementations::secret_access::set;
pub use implementations::secret_access::values;

use enums::place::Place;
use enums::unreadable::Unreadable;
use implementations::place::META;
use implementations::plain_file::with_plain_file;
use implementations::secret_access::Secrets;
use structs::cached::Cached;
use structs::stamp::Stamp;
use structs::state::State;
use structs::store::Store;
