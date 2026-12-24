use flux_agent::AgentDescriptor;
use gpui::SharedString;

use crate::base::icons::IconName;

/// What stands before a page's name.
#[derive(Clone)]
pub(in crate::frame::ui::settings_view) enum PageIcon {
    Named(IconName),
    /// The plugin's own icon, by its asset path.
    File(SharedString),
    /// The agent's mark in its colors.
    Agent(Box<AgentDescriptor>),
}
