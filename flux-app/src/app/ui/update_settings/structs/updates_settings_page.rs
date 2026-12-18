use gpui::{Entity, Subscription};

use crate::app::updates::Updates;

/// The page, made when Settings first show it.
pub struct UpdatesSettingsPage {
    pub(in crate::app::ui::update_settings) updates: Option<Entity<Updates>>,
    pub(in crate::app::ui::update_settings) _subscription: Option<Subscription>,
}
