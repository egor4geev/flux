use std::process::Child;
use std::sync::Arc;
use std::sync::atomic::AtomicU32;
use std::sync::mpsc::Receiver;

/// A program with its lines, both of its outputs in one, in the order they were written.
pub(in crate::services::test_process) struct Program {
    pub(in crate::services::test_process) child: Child,
    pub(in crate::services::test_process) lines: Receiver<String>,
    /// Where its id is while it runs.
    pub(in crate::services::test_process) pid: Arc<AtomicU32>,
}
