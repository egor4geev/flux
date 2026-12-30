use std::collections::HashMap;

use gpui::EntityId;

use crate::run::ui::panel::RunBody;

/// What still runs of the tabs that are gone, whichever window they were in: asked to end, and
/// ended if it doesn't. By the entity of its terminal.
#[derive(Default)]
pub(in crate::run::ui::panel) struct EndingRuns {
    pub(in crate::run::ui::panel) bodies: HashMap<EntityId, RunBody>,
}
