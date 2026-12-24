use gpui::{Entity, Subscription};

use crate::frame::ui::settings_look::{FontButton, LeadTo, OpenFonts};
use crate::plugins::PluginStore;

/// Settings → Interface: the sizes, the fonts, the look of the panels, the icons of files.
pub(in crate::frame::ui) struct InterfaceView {
    pub(in crate::frame::ui::settings_look) plugins: Entity<PluginStore>,
    /// Leads to where more sets of icons are.
    pub(in crate::frame::ui::settings_look) more_icons: LeadTo,
    pub(in crate::frame::ui::settings_look) interface_font: FontButton,
    pub(in crate::frame::ui::settings_look) code_font: FontButton,
    pub(in crate::frame::ui::settings_look) fonts: Option<OpenFonts>,
    pub(in crate::frame::ui::settings_look) _subscriptions: Vec<Subscription>,
}
