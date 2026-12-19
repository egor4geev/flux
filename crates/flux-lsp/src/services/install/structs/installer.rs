use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use crate::services::install::{Progress, Sources};

pub(in crate::services::install) struct Installer<'a> {
    pub(in crate::services::install) dir: PathBuf,
    pub(in crate::services::install) sources: Sources,
    pub(in crate::services::install) progress: &'a (dyn Fn(Progress) + Sync),
    pub(in crate::services::install) cancel: &'a AtomicBool,
}
