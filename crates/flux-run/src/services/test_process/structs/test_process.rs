use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32};

/// Tests that run. Dropped, it stops them.
pub struct TestProcess {
    pub(in crate::services::test_process) stop: Arc<AtomicBool>,
    /// The program that runs now, the runner or what goes before it; 0 between them.
    pub(in crate::services::test_process) pid: Arc<AtomicU32>,
}
