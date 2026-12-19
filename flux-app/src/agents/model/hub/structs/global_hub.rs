use gpui::Entity;

use crate::agents::model::hub::ClaudeHub;

pub(in crate::agents::model::hub) struct GlobalHub(
    pub(in crate::agents::model::hub) Entity<ClaudeHub>,
);
