use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{EntityId, WeakEntity};

use crate::base::model::links::{Answer, Pattern};
use crate::plugins::PluginStore;

#[derive(Default)]
pub(in crate::base::model::links) struct Registry {
    pub(in crate::base::model::links) patterns: Vec<Rc<Pattern>>,
    /// The windows' plugin hubs that set patterns: where clicks and hovers go.
    pub(in crate::base::model::links) stores: HashMap<EntityId, WeakEntity<PluginStore>>,
    pub(in crate::base::model::links) next_request: u64,
    /// Tooltips waiting for their plugin's `links.describe`: (the plugin, what to do with it).
    pub(in crate::base::model::links) waiting: HashMap<u64, (Arc<str>, Answer)>,
}
