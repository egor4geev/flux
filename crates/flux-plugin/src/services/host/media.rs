//! `media` host implementation (API 0.10): offline audio decoding, video storyboard extraction,
//! and image downscaling backed by `flux-media`.
//!
//! Runs synchronously on the plugin's thread (never touches the UI thread) and credits elapsed
//! host decoding time to `HostState::waited` so media decoding doesn't trip the per-call watchdog.
//! Every input path is strictly sandboxed to the plugin's own data directory or installation
//! folder (canonicalized to defeat symlink escapes).

/// The code, by purpose: the WIT interfaces answered for the plugin's `State`, `HostState`'s
/// methods (named as its file), the functions.
mod implementations {
    pub(super) mod media_host;
    pub(super) mod media_paths;
}

use implementations::media_paths::allowed_media_path;
