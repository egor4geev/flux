use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui::EntityId;

use crate::model::links::LinkSink;
use crate::model::links::{Answer, Pattern};

#[derive(Default)]
pub(in crate::model::links) struct Registry {
    pub(in crate::model::links) patterns: Vec<Rc<Pattern>>,
    /// The windows' plugin hubs that set patterns: where clicks and hovers go.
    pub(in crate::model::links) stores: HashMap<EntityId, Rc<LinkSink>>,
    pub(in crate::model::links) next_request: u64,
    /// Tooltips waiting for their plugin's `links.describe`: (the plugin, what to do with it).
    pub(in crate::model::links) waiting: HashMap<u64, (Arc<str>, Answer)>,
}
