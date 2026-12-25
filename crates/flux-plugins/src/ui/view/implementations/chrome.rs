use flux_plugin::manifest::ToolWindowLocation;

use crate::ui::view::Chrome;

impl Chrome {
    /// How a window of the manifest's `location` is framed.
    pub fn of(location: ToolWindowLocation) -> Self {
        match location {
            ToolWindowLocation::Island => Chrome::Island,
            ToolWindowLocation::Left => Chrome::Left,
            ToolWindowLocation::Editor => Chrome::Tab,
            ToolWindowLocation::Dialog => Chrome::Dialog,
            ToolWindowLocation::Settings => Chrome::Settings,
            ToolWindowLocation::Window => Chrome::Window,
        }
    }

    /// The window's search is the plugin's (⌘F, API 0.5); a dialog and a Settings block leave it to
    /// Flux.
    pub(in crate::ui::view) fn has_search(self) -> bool {
        !matches!(self, Chrome::Dialog | Chrome::Settings)
    }

    /// Esc in a field is the plugin's (`cancelled`, API 0.5): in a window of the layout; over the
    /// app, it closes the window.
    pub(in crate::ui::view) fn hears_cancel(self) -> bool {
        matches!(self, Chrome::Island | Chrome::Tab | Chrome::Left)
    }
}
