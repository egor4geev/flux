//! A plugin shipped inside Flux.

/// A plugin shipped inside Flux: its files, embedded at build time (paths relative to its
/// folder, `/`-separated).
#[derive(Debug, Clone, Copy)]
pub struct Bundled {
    pub files: &'static [(&'static str, &'static [u8])],
}
