use std::sync::{Arc, RwLock};

use crate::flows::model::host::MirrorState;

/// Thread-safe snapshot of Flux host state mirrored from GPUI globals onto background threads.
#[derive(Clone, Default)]
pub(crate) struct FlowHostMirrors {
    pub(in crate::flows) inner: Arc<RwLock<MirrorState>>,
}
