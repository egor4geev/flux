use crate::api::DebugAdapter;

/// The adapters Flux knows, each id once.
#[derive(Clone, Debug, PartialEq)]
pub struct AdapterRegistry {
    pub(in crate::model::adapters) adapters: Vec<DebugAdapter>,
}
