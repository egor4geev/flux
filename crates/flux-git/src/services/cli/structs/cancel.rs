use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// A cancellation flag shared with a running operation: [`Cancel::cancel`] kills the git process.
#[derive(Debug, Clone, Default)]
pub struct Cancel(pub(in crate::services::cli) Arc<AtomicBool>);
