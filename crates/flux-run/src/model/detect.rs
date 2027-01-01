//! Root manifests and one-level directories only. Never invoke project tools during discovery.

mod implementations {
    pub(super) mod cargo;
    pub(super) mod cmake;
    pub(super) mod detection;
    pub(super) mod go;
    pub(super) mod make;
    pub(super) mod node;
    pub(super) mod python;
    pub(super) mod target;
}

pub use implementations::detection::{detect_project, load_all};
