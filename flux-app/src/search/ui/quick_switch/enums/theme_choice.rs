use crate::base::theme::Appearance;

/// How a theme picked in Quick Switch is applied. With Sync with OS on, a theme of the system's
/// current appearance becomes the theme of that appearance; a theme of the other one means the
/// person wants it now: following macOS stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::search::ui::quick_switch) enum ThemeChoice {
    Select,
    SelectFor(Appearance),
    StopSyncAndSelect,
}
