use std::collections::HashMap;

use crate::api::AutomationTarget;

// --- Targets offered to the pickers (`set-targets`, API 0.9) ---

#[derive(Default)]
pub(in crate::model::automation) struct TargetRegistry {
    /// By plugin: the instance that set them, and the targets.
    pub(in crate::model::automation) by_plugin: HashMap<String, (u64, Vec<AutomationTarget>)>,
    pub(in crate::model::automation) subscribers:
        Vec<futures::channel::mpsc::UnboundedSender<String>>,
}
