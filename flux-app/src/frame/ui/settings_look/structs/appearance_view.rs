use std::rc::Rc;

use gpui::{App, Entity, SharedString, Subscription, Window};

use crate::base::landscape::LandscapeCards;
use crate::plugins::PluginStore;

/// Goes to another page of Settings.
pub(in crate::frame::ui::settings_look) type LeadTo = Rc<dyn Fn(&mut Window, &mut App)>;

/// Settings → Appearance: the mode, the scheme, the accent, the colors of the code.
pub(in crate::frame::ui) struct AppearanceView {
    /// Leads to where more themes are.
    pub(in crate::frame::ui::settings_look) more_themes: LeadTo,
    /// Leads to the field for a color of one's own, once it is there.
    pub(in crate::frame::ui::settings_look) to_own_color: LeadTo,
    pub(in crate::frame::ui::settings_look) plugins: Entity<PluginStore>,
    /// The landscapes on the schemes' cards.
    pub(in crate::frame::ui::settings_look) pictures: Entity<LandscapeCards>,
    /// The scheme shown over the whole window while the mouse is on its card.
    pub(in crate::frame::ui::settings_look) tried: Option<SharedString>,
    /// The field for a color of one's own is open.
    pub(in crate::frame::ui::settings_look) own_color: bool,
    pub(in crate::frame::ui::settings_look) _subscriptions: Vec<Subscription>,
}
