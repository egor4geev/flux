/// RAII guard for a plugin instance that receives `Event::TriggersChanged`.
pub(crate) struct TriggerListener {
    pub(in crate::model::automation) id: u64,
}
