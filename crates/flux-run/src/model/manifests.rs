//! The files that say how a project is built and run.

mod implementations {
    pub(super) mod files;
}

pub(in crate::model) use implementations::files::{children, dirs, manifest, read};
