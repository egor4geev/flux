use gpui::Entity;

use crate::app::ui::updates::Updates;

pub(in crate::app::ui::updates) struct GlobalUpdates(
    pub(in crate::app::ui::updates) Entity<Updates>,
);
