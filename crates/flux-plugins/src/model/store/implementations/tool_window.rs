use flux_plugin::manifest::ToolWindowLocation;
use gpui::SharedString;

use crate::base::icons::IconName;
use crate::model::store::ToolWindow;

impl ToolWindow {
    /// A window among the editor's tabs (`location = "editor"`), or a tab of a window with tabs.
    pub fn in_editor(&self) -> bool {
        self.location == ToolWindowLocation::Editor
    }

    /// A window of the island on the left (`location = "left"`, API 0.5).
    pub fn on_left(&self) -> bool {
        self.location == ToolWindowLocation::Left
    }

    /// A window of the island on the right (`location = "island"`): an icon at the launchpad's
    /// bottom.
    pub fn on_right(&self) -> bool {
        self.location == ToolWindowLocation::Island
    }

    /// A dialog (`location = "dialog"`, API 0.5): the plugin shows and hides it.
    pub fn in_dialog(&self) -> bool {
        self.location == ToolWindowLocation::Dialog
    }

    /// A large window over the app (`location = "window"`, API 0.12): an icon at the launchpad's
    /// bottom opens it.
    pub fn is_large(&self) -> bool {
        self.location == ToolWindowLocation::Window
    }

    /// A block of the plugin's Settings page (`location = "settings"`, API 0.5): the page shows
    /// it.
    pub fn in_settings(&self) -> bool {
        self.location == ToolWindowLocation::Settings
    }

    /// Over the app rather than in the layout: a dialog or a large window.
    pub fn over_the_app(&self) -> bool {
        self.in_dialog() || self.is_large()
    }

    /// The asset path of its icon; a puzzle piece without one.
    pub fn icon_path(&self) -> SharedString {
        self.icon
            .clone()
            .unwrap_or_else(|| IconName::Puzzle.path().into())
    }

    /// The user opens it — its launchpad icon, the palette, its keys: not a window with tabs
    /// (the plugin opens those) nor one of its tabs, not a dialog (the plugin shows it) nor a
    /// block of the Settings page (the page does).
    pub fn openable(&self) -> bool {
        !self.tabs && self.tab_of.is_none() && !self.in_dialog() && !self.in_settings()
    }
}
