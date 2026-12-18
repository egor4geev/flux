use gpui::Entity;

use crate::agents::services::hub::ClaudeHub;

pub(in crate::agents::services::hub) struct GlobalHub(
    pub(in crate::agents::services::hub) Entity<ClaudeHub>,
);
