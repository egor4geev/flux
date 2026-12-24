use crate::frame::ui::launchpad::DropPlace;

/// Where what is dragged over the scheme of the window would land.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::frame::ui::settings_look) enum DeskDrop {
    /// A tool: between the others on a strip, or off the strips.
    Tool(DropPlace),
    /// An indicator: on the status bar or off it.
    Status(bool),
}
