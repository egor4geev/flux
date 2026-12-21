use gpui::Entity;

use crate::model::hub::ClaudeHub;

pub(in crate::model::hub) struct GlobalHub(pub(in crate::model::hub) Entity<ClaudeHub>);
