use crate::model::automation::{OfferedTargets, notify_targets, target_registry};

impl Drop for OfferedTargets {
    fn drop(&mut self) {
        let mut reg = target_registry().lock().unwrap_or_else(|p| p.into_inner());
        if reg
            .by_plugin
            .get(&self.plugin)
            .is_some_and(|(owner, _)| *owner == self.id)
        {
            reg.by_plugin.remove(&self.plugin);
            notify_targets(&mut reg, &self.plugin);
        }
    }
}
