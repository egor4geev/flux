use gpui::Entity;

use crate::app::services::updates::Updates;

pub(in crate::app::services::updates) struct GlobalUpdates(
    pub(in crate::app::services::updates) Entity<Updates>,
);
