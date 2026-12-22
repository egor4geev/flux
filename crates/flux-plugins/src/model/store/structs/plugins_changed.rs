/// The plugins changed on disk or were turned on or off (part 10.7): an install, a removal, the
/// switch of Settings → Plugins in any window, the welcome guide installing without a window. Every
/// window's store follows the count ([`PluginStore::follow_changes`](crate::model::store::PluginStore::follow_changes)).
#[derive(Default)]
pub(in crate::model::store) struct PluginsChanged {
    pub(in crate::model::store) generation: u64,
}
