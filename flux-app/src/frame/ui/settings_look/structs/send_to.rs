use gpui::Action;

/// Sends the tool whose menu is open to a place, by its number in
/// [`ToolZone::ALL`](crate::base::settings::ToolZone::ALL).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = settings_panels, no_json)]
pub(in crate::frame::ui::settings_look) struct SendTo(
    pub(in crate::frame::ui::settings_look) usize,
);
