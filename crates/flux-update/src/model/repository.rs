//! Where Flux's releases live: the repository, the key its archives are signed with, a release's
//! page.

use crate::version::Version;

/// The repository of Flux's releases.
pub const REPOSITORY: &str = "egor4geev/flux";

/// The public half of the key CI signs update archives with (Ed25519, 32 bytes, base64). A build
/// for a manual check of updates may bring its own: `FLUX_UPDATE_PUBLIC_KEY` at build time.
pub const PUBLIC_KEY: &str = match option_env!("FLUX_UPDATE_PUBLIC_KEY") {
    Some(key) => key,
    None => "8a+nn8MrB6v+8Lf2oM2Ne2RwdiUUE73Vw9dVO+8lmGI=",
};

/// The page of a release: the notes, the downloads (`notes_url` of an older manifest may be
/// missing).
pub fn release_page(version: &Version) -> String {
    format!("https://github.com/{REPOSITORY}/releases/tag/v{version}")
}
