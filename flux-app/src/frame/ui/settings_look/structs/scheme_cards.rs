use gpui::{Entity, SharedString, Subscription};

use crate::base::landscape::LandscapeCards;

/// The cards of the color schemes, on their page of Settings and in the first run.
pub(crate) struct SchemeCards {
    /// How many stand in a row; none — by the width of the window.
    pub(in crate::frame::ui::settings_look) columns: Option<u16>,
    /// The height of a card's picture.
    pub(in crate::frame::ui::settings_look) height: f32,
    pub(in crate::frame::ui::settings_look) pictures: Entity<LandscapeCards>,
    /// The scheme shown over the whole window while the mouse is on its card.
    pub(in crate::frame::ui::settings_look) tried: Option<SharedString>,
    pub(in crate::frame::ui::settings_look) _subscriptions: Vec<Subscription>,
}
