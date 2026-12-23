use gpui::EntityId;

use crate::project::api::{AreaWidths, SavedChatPlace};
use crate::workspace::areas::{TabArea, TabAreas};

/// The areas from left to right.
#[allow(dead_code, reason = "part 2A of beta 2 draws the areas")]
const COLUMNS: [TabArea; 3] = [TabArea::Left, TabArea::Center, TabArea::Right];

fn column(area: TabArea) -> usize {
    match area {
        TabArea::Left => 0,
        TabArea::Center => 1,
        TabArea::Right => 2,
    }
}

impl TabAreas {
    /// The area that has the keyboard, or had it last.
    pub(in crate::workspace) fn focused(&self) -> TabArea {
        self.focused
    }

    pub(in crate::workspace) fn widths(&self) -> AreaWidths {
        self.widths
    }

    #[allow(dead_code, reason = "part 2A of beta 2 draws the areas")]
    pub(in crate::workspace) fn set_widths(&mut self, widths: AreaWidths) {
        self.widths = widths;
    }

    /// The tab in sight in each area, as the project's state follows it.
    pub(in crate::workspace) fn in_sight(&self) -> [Option<EntityId>; 3] {
        self.shown
    }

    /// Whether the tab is the one in sight in its area.
    pub(in crate::workspace) fn is_shown(&self, area: TabArea, id: EntityId) -> bool {
        self.shown[column(area)] == Some(id)
    }

    /// The tab comes into sight in its area, and the area takes the keyboard.
    pub(in crate::workspace) fn focus(&mut self, area: TabArea, id: EntityId) {
        self.focused = area;
        self.show(area, id);
    }

    /// The tab comes into sight in its area; the keyboard stays where it is.
    pub(in crate::workspace) fn show(&mut self, area: TabArea, id: EntityId) {
        self.shown[column(area)] = Some(id);
    }

    /// The places of an area's tabs in the window's list.
    pub(in crate::workspace) fn tabs_of(tabs: &[(EntityId, TabArea)], area: TabArea) -> Vec<usize> {
        let of_area =
            |(index, tab): (usize, &(EntityId, TabArea))| (tab.1 == area).then_some(index);
        tabs.iter().enumerate().filter_map(of_area).collect()
    }

    /// The areas in sight from left to right: those with tabs, and the center.
    #[allow(dead_code, reason = "part 2A of beta 2 draws the areas")]
    pub(in crate::workspace) fn open(tabs: &[(EntityId, TabArea)]) -> Vec<TabArea> {
        COLUMNS
            .into_iter()
            .filter(|area| *area == TabArea::Center || tabs.iter().any(|tab| tab.1 == *area))
            .collect()
    }

    /// The place of the tab in sight in an area; its first tab if the one in sight is gone.
    pub(in crate::workspace) fn shown_in(
        &self,
        tabs: &[(EntityId, TabArea)],
        area: TabArea,
    ) -> Option<usize> {
        let shown = self.shown[column(area)];
        tabs.iter()
            .position(|tab| tab.1 == area && Some(tab.0) == shown)
            .or_else(|| tabs.iter().position(|tab| tab.1 == area))
    }

    /// The tab at `index` of the list is about to go. In its place the area shows the tab to the
    /// right, and for the last one the tab to the left; an area left without tabs gives the
    /// keyboard to the center, or to the one that still has tabs.
    pub(in crate::workspace) fn close(&mut self, tabs: &[(EntityId, TabArea)], index: usize) {
        let Some(&(id, area)) = tabs.get(index) else {
            return;
        };
        let of_area = Self::tabs_of(tabs, area);
        if self.is_shown(area, id) {
            let place = of_area.iter().position(|tab| *tab == index).unwrap_or(0);
            let next = of_area
                .get(place + 1)
                .or_else(|| place.checked_sub(1).and_then(|place| of_area.get(place)));
            self.shown[column(area)] = next.map(|next| tabs[*next].0);
        }
        if of_area.len() == 1 && self.focused == area {
            self.focused = [TabArea::Center, TabArea::Left, TabArea::Right]
                .into_iter()
                .find(|other| *other != area && tabs.iter().any(|tab| tab.1 == *other))
                .unwrap_or_default();
        }
    }

    /// Takes over the areas of a saved state; the documents bring their own places, the chats take
    /// theirs with [`Self::take_chat`].
    pub(in crate::workspace) fn restore(
        &mut self,
        focused: TabArea,
        widths: AreaWidths,
        chats: Vec<SavedChatPlace>,
    ) {
        self.focused = focused;
        self.widths = widths;
        self.awaited = chats;
    }

    /// Where a chat coming back stood, by its session; asked once.
    pub(in crate::workspace) fn take_chat(&mut self, session: &str) -> Option<SavedChatPlace> {
        let place = self
            .awaited
            .iter()
            .position(|chat| chat.session == session)?;
        Some(self.awaited.remove(place))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u64) -> EntityId {
        EntityId::from(n)
    }

    /// Two tabs on the left, two in the center, one on the right, mixed in the list.
    fn tabs() -> Vec<(EntityId, TabArea)> {
        vec![
            (id(1), TabArea::Center),
            (id(2), TabArea::Left),
            (id(3), TabArea::Center),
            (id(4), TabArea::Right),
            (id(5), TabArea::Left),
        ]
    }

    #[test]
    fn an_area_shows_its_tabs_in_the_order_of_the_list() {
        let tabs = tabs();
        assert_eq!(TabAreas::tabs_of(&tabs, TabArea::Left), [1, 4]);
        assert_eq!(TabAreas::tabs_of(&tabs, TabArea::Center), [0, 2]);
        assert_eq!(TabAreas::open(&tabs), COLUMNS);
        assert_eq!(TabAreas::open(&tabs[..1]), [TabArea::Center]);
        assert_eq!(TabAreas::open(&[]), [TabArea::Center]);
    }

    #[test]
    fn the_first_tab_stands_in_for_one_that_is_gone() {
        let mut areas = TabAreas::default();
        areas.focus(TabArea::Left, id(5));
        assert_eq!(areas.shown_in(&tabs(), TabArea::Left), Some(4));
        assert_eq!(areas.shown_in(&tabs(), TabArea::Right), Some(3));
        areas.show(TabArea::Left, id(9));
        assert_eq!(areas.shown_in(&tabs(), TabArea::Left), Some(1));
        assert_eq!(areas.shown_in(&tabs()[..1], TabArea::Left), None);
        assert_eq!(areas.focused(), TabArea::Left);
    }

    #[test]
    fn closing_a_tab_shows_its_neighbor_in_the_same_area() {
        let mut areas = TabAreas::default();
        areas.focus(TabArea::Center, id(1));
        areas.close(&tabs(), 0);
        assert!(areas.is_shown(TabArea::Center, id(3)));
        // The last one gives way to the one on its left.
        areas.focus(TabArea::Left, id(5));
        areas.close(&tabs(), 4);
        assert!(areas.is_shown(TabArea::Left, id(2)));
        // One out of sight changes nothing.
        areas.close(&tabs(), 4);
        assert!(areas.is_shown(TabArea::Left, id(2)));
        assert_eq!(areas.focused(), TabArea::Left);
    }

    #[test]
    fn an_area_goes_with_its_last_tab() {
        let mut areas = TabAreas::default();
        areas.focus(TabArea::Right, id(4));
        areas.close(&tabs(), 3);
        assert_eq!(areas.focused(), TabArea::Center);
        assert_eq!(areas.in_sight()[2], None);
        // With the center empty the keyboard goes to the side that has tabs.
        let sides = [(id(2), TabArea::Left), (id(4), TabArea::Right)];
        areas.focus(TabArea::Right, id(4));
        areas.close(&sides, 1);
        assert_eq!(areas.focused(), TabArea::Left);
        areas.close(&sides[..1], 0);
        assert_eq!(areas.focused(), TabArea::Center);
    }

    #[test]
    fn a_chat_takes_its_saved_place_once() {
        let place = SavedChatPlace {
            session: "5f0c".into(),
            area: TabArea::Left,
            shown: true,
        };
        let mut areas = TabAreas::default();
        areas.restore(TabArea::Right, AreaWidths::default(), vec![place.clone()]);
        assert_eq!(areas.focused(), TabArea::Right);
        assert_eq!(areas.take_chat("other"), None);
        assert_eq!(areas.take_chat("5f0c"), Some(place));
        assert_eq!(areas.take_chat("5f0c"), None);
    }
}
