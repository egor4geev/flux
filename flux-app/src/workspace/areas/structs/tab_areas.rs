use gpui::EntityId;

use crate::project::api::{AreaWidths, SavedChatPlace};
use crate::workspace::areas::TabArea;

/// What is in sight in the areas of tabs. The tabs are known by their items and passed in as the
/// window's list, `(item, area)` in order, so that the model is checked without a window.
#[derive(Debug, Default)]
pub(in crate::workspace) struct TabAreas {
    /// The area that has the keyboard, or had it last: new tabs open in it.
    pub(in crate::workspace::areas) focused: TabArea,
    /// The tab in sight in each area: left, center, right.
    pub(in crate::workspace::areas) shown: [Option<EntityId>; 3],
    /// The side areas' shares of the editor area.
    pub(in crate::workspace::areas) widths: AreaWidths,
    /// Where the chats of the saved state stood: each takes its place as its session comes back.
    pub(in crate::workspace::areas) awaited: Vec<SavedChatPlace>,
    /// There is no room for the side areas: all tabs show in the center's strip.
    pub(in crate::workspace::areas) folded: bool,
    /// The area the next tab lands in, whatever has the keyboard.
    pub(in crate::workspace::areas) landing: Option<TabArea>,
    /// The area that had the keyboard at the last quit, until the user touches the tabs.
    pub(in crate::workspace::areas) restored: Option<TabArea>,
    /// The chat that had the keyboard at the last quit is back: it is to come forward.
    pub(in crate::workspace::areas) returned: Option<String>,
}
