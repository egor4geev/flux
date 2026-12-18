use std::sync::{Arc, RwLock};

use crate::flows::services::host::MirrorState;

/// Thread-safe snapshot of Flux host state mirrored from GPUI globals onto background threads.
#[derive(Clone, Default)]
pub(crate) struct FlowHostMirrors {
    pub(in crate::flows::services::host) inner: Arc<RwLock<MirrorState>>,
}
