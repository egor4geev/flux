use gpui::{App, EntityId};

use crate::project::state::SavedChatPlace;
use crate::workspace::Workspace;
use crate::workspace::areas::{TabArea, TabAreas};

impl Workspace {
    /// The window's tabs as the areas know them: the item and its area, in order.
    pub(in crate::workspace) fn tab_places(&self) -> Vec<(EntityId, TabArea)> {
        let place = |tab: &crate::workspace::Tab| (tab.item.entity_id(), tab.area);
        self.tabs.iter().map(place).collect()
    }

    /// The place in [`Workspace::tabs`] of the tab in sight in the area with the keyboard.
    pub(in crate::workspace) fn focused_tab(&self) -> Option<usize> {
        self.areas
            .shown_in(&self.tab_places(), self.areas.focused())
    }

    /// Where the chats stand, for the project's state: those out of the center, and those in sight.
    pub(in crate::workspace) fn chat_places(&self, cx: &App) -> Vec<SavedChatPlace> {
        let place = |tab: &crate::workspace::Tab| {
            let session = tab.item.claude()?.read(cx).session().read(cx);
            let shown = self.areas.is_shown(tab.area, tab.item.entity_id());
            (shown || tab.area != TabArea::Center).then_some(SavedChatPlace {
                session: session.session_id()?.to_string(),
                area: tab.area,
                shown,
            })
        };
        self.tabs.iter().filter_map(place).collect()
    }

    /// The tab at `index` moves to another area and is in sight there, with the keyboard.
    #[allow(dead_code, reason = "part 2A of beta 2 draws the areas")]
    pub(in crate::workspace) fn move_to_area(
        &mut self,
        index: usize,
        area: TabArea,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) {
        let places = self.tab_places();
        if places.get(index).is_none_or(|place| place.1 == area) {
            return;
        }
        // Where it was, its neighbor comes into sight, as if it had closed.
        self.areas.close(&places, index);
        self.tabs[index].area = area;
        self.activate(index, window, cx);
    }

    /// The areas in sight, from left to right.
    #[allow(dead_code, reason = "part 2A of beta 2 draws the areas")]
    pub(in crate::workspace) fn open_areas(&self) -> Vec<TabArea> {
        TabAreas::open(&self.tab_places())
    }
}
