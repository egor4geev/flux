use std::process::ExitStatus;

/// A program that has run to its end.
pub(in crate::services::install) struct Finished {
    pub(in crate::services::install) status: ExitStatus,
    pub(in crate::services::install) stdout: Vec<u8>,
    pub(in crate::services::install) stderr: Vec<u8>,
}
