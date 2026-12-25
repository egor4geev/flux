use gpui::{Entity, Subscription};

use crate::base::landscape::LandscapeCards;

/// Settings → Landscape: the scene, the time of day, the motion.
pub(in crate::frame::ui) struct LandscapeView {
    pub(in crate::frame::ui::settings_look) pictures: Entity<LandscapeCards>,
    pub(in crate::frame::ui::settings_look) _subscriptions: Vec<Subscription>,
}
