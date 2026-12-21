use gpui::Entity;

use crate::model::hub::AgentHub;

pub(in crate::model::hub) struct GlobalHub(pub(in crate::model::hub) Entity<AgentHub>);
