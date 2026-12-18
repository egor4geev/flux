//! `FLUX_GIT_LOG=1`: the store's timings on stderr.

use std::sync::OnceLock;

/// `FLUX_GIT_LOG=1`: refresh timings and skipped events go to stderr.
pub(in crate::git::model::store) fn log(message: impl FnOnce() -> String) {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    if *ENABLED.get_or_init(|| std::env::var_os("FLUX_GIT_LOG").is_some_and(|v| !v.is_empty())) {
        eprintln!("flux git: {}", message());
    }
}
