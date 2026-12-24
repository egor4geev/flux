use std::io;

use crate::project::services::new_project::{Destination, Unfinished};

/// Why a project wasn't written.
#[derive(Debug)]
pub(crate) enum WriteError {
    /// The place doesn't suit; nothing was made.
    Refused(Destination),
    /// The folder itself couldn't be made; nothing was.
    Folder(io::Error),
    /// Some of it is on the disk.
    Unfinished(Unfinished),
}
