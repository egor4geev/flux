/// The instance's targets in the registry: dropped with the instance (the plugin stopped,
/// reloaded, turned off), they go — unless another instance of the plugin set newer ones.
pub(crate) struct OfferedTargets {
    pub(in crate::model::automation) id: u64,
    pub(in crate::model::automation) plugin: String,
}
