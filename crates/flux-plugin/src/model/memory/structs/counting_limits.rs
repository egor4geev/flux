use std::sync::Arc;

use wasmtime::StoreLimits;

use crate::model::memory::Usage;

/// The store's limits ([`StoreLimits`]) that also count what its memories take.
pub(crate) struct CountingLimits {
    pub(in crate::model::memory) inner: StoreLimits,
    pub(in crate::model::memory) usage: Arc<Usage>,
}
