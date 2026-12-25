use gpui::EntityId;

use crate::project::api::{AreaWidths, SavedChatPlace};
use crate::workspace::areas::{TabArea, TabAreas};

/// The areas from left to right.
pub(in crate::workspace::areas) const COLUMNS: [TabArea; 3] =
    [TabArea::Left, TabArea::Center, TabArea::Right];

pub(in crate::workspace::areas) fn column(area: TabArea) -> usize {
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

    /// No tab of the area comes into sight: the center left empty takes the keyboard, so that the
    /// next file opens there.
    pub(in crate::workspace) fn focus_empty(&mut self, area: TabArea) {
        self.focused = area;
        self.shown[column(area)] = None;
    }

    /// The side areas don't fit: their tabs show in the strip of the center, each keeping its area.
    pub(in crate::workspace) fn folded(&self) -> bool {
        self.folded
    }

    pub(in crate::workspace) fn set_folded(&mut self, folded: bool) {
        self.folded = folded;
    }

    /// Whether the tab is drawn: the one in sight in its area; folded, only the one with the
    /// keyboard.
    pub(in crate::workspace) fn in_view(&self, area: TabArea, id: EntityId) -> bool {
        self.is_shown(area, id) && (!self.folded || area == self.focused)
    }

    /// The tabs of the strip an area's tabs are in, in its order: the area's own; folded, those of
    /// all areas from left to right.
    pub(in crate::workspace) fn strip(
        &self,
        tabs: &[(EntityId, TabArea)],
        area: TabArea,
    ) -> Vec<usize> {
        if !self.folded {
            return Self::tabs_of(tabs, area);
        }
        COLUMNS
            .into_iter()
            .flat_map(|area| Self::tabs_of(tabs, area))
            .collect()
    }

    /// The next tab goes to this area whatever has the keyboard: it was dropped there, or the
    /// command says so.
    pub(in crate::workspace) fn land_in(&mut self, area: TabArea) {
        self.landing = Some(area);
    }

    /// Where the tab about to land goes, asked once.
    pub(in crate::workspace) fn take_landing(&mut self) -> Option<TabArea> {
        self.landing.take()
    }

    /// The area a tab nobody placed opens in: the one with the keyboard, unless it is a side one
    /// left without tabs.
    pub(in crate::workspace) fn opening_in(&self, tabs: &[(EntityId, TabArea)]) -> TabArea {
        match tabs.iter().any(|tab| tab.1 == self.focused) {
            true => self.focused,
            false => TabArea::Center,
        }
    }

    /// The place in the list of a tab that lands in `area` at `place` among its tabs (`None` —
    /// after the one in sight), counted before it leaves the place it has now.
    pub(in crate::workspace) fn landing_place(
        &self,
        tabs: &[(EntityId, TabArea)],
        area: TabArea,
        place: Option<usize>,
    ) -> usize {
        let of_area = Self::tabs_of(tabs, area);
        let after = |index: usize| index + 1;
        match place {
            Some(place) => match of_area.get(place) {
                Some(index) => *index,
                None => of_area.last().copied().map_or(tabs.len(), after),
            },
            None => self.shown_in(tabs, area).map_or(tabs.len(), after),
        }
    }

    /// Folded, the strip holds the tabs of several areas: a tab dropped at `place` of it stays in
    /// its area while a neighbor there is of the same one, and otherwise joins the neighbor's.
    pub(in crate::workspace) fn folded_landing(
        &self,
        tabs: &[(EntityId, TabArea)],
        from: Option<usize>,
        place: usize,
    ) -> (TabArea, usize) {
        let strip = self.strip(tabs, TabArea::Center);
        let before = place.checked_sub(1).and_then(|place| strip.get(place));
        let neighbors = [before, strip.get(place)];
        let areas = neighbors.map(|index| index.map(|index| tabs[*index].1));
        let own = from.map(|from| tabs[from].1);
        let area = match own.filter(|own| areas.contains(&Some(*own))) {
            Some(own) => own,
            None => areas[0].or(areas[1]).unwrap_or_default(),
        };
        let place = strip[..place.min(strip.len())]
            .iter()
            .filter(|index| tabs[**index].1 == area)
            .count();
        (area, place)
    }

    /// The area ⌥⇥ goes to from the one with the keyboard, wrapping around: `step` = 1 is the next
    /// one to the right. `None` — there is no other one with tabs in sight.
    pub(in crate::workspace) fn neighbor(
        &self,
        tabs: &[(EntityId, TabArea)],
        step: isize,
    ) -> Option<TabArea> {
        if self.folded {
            return None;
        }
        let open: Vec<TabArea> = COLUMNS
            .into_iter()
            .filter(|area| *area == self.focused || tabs.iter().any(|tab| tab.1 == *area))
            .collect();
        let at = open.iter().position(|area| *area == self.focused)? as isize;
        let next = open[(at + step).rem_euclid(open.len() as isize) as usize];
        (next != self.focused).then_some(next)
    }

    /// The places of an area's tabs in the window's list.
    pub(in crate::workspace) fn tabs_of(tabs: &[(EntityId, TabArea)], area: TabArea) -> Vec<usize> {
        let of_area =
            |(index, tab): (usize, &(EntityId, TabArea))| (tab.1 == area).then_some(index);
        tabs.iter().enumerate().filter_map(of_area).collect()
    }

    /// The areas in sight from left to right: those with tabs, and the center.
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

    /// The tab a window starts with when none of those that are back (the ones from the place
    /// `from` on) had the keyboard — a chat had it, and comes back after them: one that is in
    /// sight, the center's before a side area's, else the first.
    pub(in crate::workspace) fn starting_tab(
        &self,
        tabs: &[(EntityId, TabArea)],
        from: usize,
    ) -> Option<usize> {
        let back = || tabs.iter().enumerate().skip(from);
        let in_sight = || back().filter(|(_, tab)| self.is_shown(tab.1, tab.0));
        in_sight()
            .find(|(_, tab)| tab.1 == TabArea::Center)
            .or_else(|| in_sight().next())
            .or_else(|| back().next())
            .map(|(index, _)| index)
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
        self.restored = Some(focused);
    }

    /// The user went to a tab or typed in one: a chat that comes back later stays behind.
    pub(in crate::workspace) fn touch(&mut self) {
        self.restored = None;
        self.returned = None;
    }

    /// The window is as it was restored; nothing the user did would be undone by a tab coming
    /// forward.
    pub(in crate::workspace) fn untouched(&self) -> bool {
        self.restored.is_some()
    }

    /// The session of the chat that had the keyboard when the project closed, once it is back;
    /// asked once.
    pub(in crate::workspace) fn take_returned(&mut self) -> Option<String> {
        self.returned.take()
    }

    /// Where a chat coming back stood, by its session; asked once.
    pub(in crate::workspace) fn take_chat(&mut self, session: &str) -> Option<SavedChatPlace> {
        let place = self
            .awaited
            .iter()
            .position(|chat| chat.session == session)?;
        let place = self.awaited.remove(place);
        if place.shown && self.restored == Some(place.area) {
            self.returned = Some(place.session.clone());
        }
        Some(place)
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
    fn a_window_starts_with_a_tab_that_was_in_sight() {
        let tabs = tabs();
        let mut areas = TabAreas::default();
        assert_eq!(areas.starting_tab(&tabs, 0), Some(0));
        areas.show(TabArea::Right, id(4));
        assert_eq!(areas.starting_tab(&tabs, 0), Some(3));
        // A chat had the keyboard: the center keeps the document it showed.
        areas.show(TabArea::Center, id(3));
        assert_eq!(areas.starting_tab(&tabs, 0), Some(2));
        // What was open before the tabs came back doesn't count.
        assert_eq!(areas.starting_tab(&tabs, 3), Some(3));
        assert_eq!(areas.starting_tab(&tabs, 4), Some(4));
        assert_eq!(areas.starting_tab(&tabs, 5), None);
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
            pinned: false,
        };
        let mut areas = TabAreas::default();
        areas.restore(TabArea::Right, AreaWidths::default(), vec![place.clone()]);
        assert_eq!(areas.focused(), TabArea::Right);
        assert_eq!(areas.take_chat("other"), None);
        assert_eq!(areas.take_chat("5f0c"), Some(place));
        assert_eq!(areas.take_chat("5f0c"), None);
    }

    #[test]
    fn folded_areas_share_one_strip_from_left_to_right() {
        let mut areas = TabAreas::default();
        areas.focus(TabArea::Center, id(3));
        areas.show(TabArea::Left, id(5));
        assert_eq!(areas.strip(&tabs(), TabArea::Left), [1, 4]);
        assert!(areas.in_view(TabArea::Left, id(5)));
        areas.set_folded(true);
        assert_eq!(areas.strip(&tabs(), TabArea::Left), [1, 4, 0, 2, 3]);
        assert!(!areas.in_view(TabArea::Left, id(5)));
        assert!(areas.in_view(TabArea::Center, id(3)));
        assert_eq!(areas.neighbor(&tabs(), 1), None);
        // Unfolded, everything is where it was.
        areas.set_folded(false);
        assert!(areas.in_view(TabArea::Left, id(5)));
    }

    #[test]
    fn a_tab_lands_at_the_marker_or_after_the_one_in_sight() {
        let mut areas = TabAreas::default();
        areas.show(TabArea::Left, id(2));
        assert_eq!(areas.landing_place(&tabs(), TabArea::Left, Some(1)), 4);
        assert_eq!(areas.landing_place(&tabs(), TabArea::Left, Some(2)), 5);
        assert_eq!(areas.landing_place(&tabs(), TabArea::Left, None), 2);
        // The first tab of an area goes after all of them.
        assert_eq!(
            areas.landing_place(&tabs()[..1], TabArea::Right, Some(0)),
            1
        );
        assert_eq!(areas.landing_place(&[], TabArea::Center, None), 0);
    }

    #[test]
    fn a_folded_strip_keeps_the_area_of_a_tab_moved_within_it() {
        let mut areas = TabAreas::default();
        areas.set_folded(true);
        // The strip: left 2 and 5, center 1 and 3, right 4.
        let lands = |from, place| areas.folded_landing(&tabs(), from, place);
        assert_eq!(lands(Some(4), 0), (TabArea::Left, 0));
        // At the border of two areas it stays in its own.
        assert_eq!(lands(Some(1), 2), (TabArea::Left, 2));
        assert_eq!(lands(Some(0), 2), (TabArea::Center, 0));
        assert_eq!(lands(Some(1), 3), (TabArea::Center, 1));
        assert_eq!(lands(None, 5), (TabArea::Right, 1));
    }

    #[test]
    fn the_keyboard_goes_around_the_areas_with_tabs() {
        let mut areas = TabAreas::default();
        areas.focus(TabArea::Center, id(1));
        assert_eq!(areas.neighbor(&tabs(), 1), Some(TabArea::Right));
        assert_eq!(areas.neighbor(&tabs(), -1), Some(TabArea::Left));
        areas.focus(TabArea::Right, id(4));
        assert_eq!(areas.neighbor(&tabs(), 1), Some(TabArea::Left));
        assert_eq!(areas.neighbor(&tabs()[..1], 1), Some(TabArea::Center));
        areas.focus(TabArea::Center, id(1));
        assert_eq!(areas.neighbor(&tabs()[..1], 1), None);
        // From the empty center to the only side, and not back into it.
        let side = [(id(2), TabArea::Left)];
        areas.focus_empty(TabArea::Center);
        assert_eq!(areas.neighbor(&side, 1), Some(TabArea::Left));
        areas.focus(TabArea::Left, id(2));
        assert_eq!(areas.neighbor(&side, 1), None);
    }

    #[test]
    fn a_new_tab_opens_where_the_keyboard_is() {
        let mut areas = TabAreas::default();
        areas.focus(TabArea::Right, id(4));
        assert_eq!(areas.opening_in(&tabs()), TabArea::Right);
        // The files of the side area are gone since the last start.
        assert_eq!(areas.opening_in(&tabs()[..3]), TabArea::Center);
        areas.land_in(TabArea::Left);
        assert_eq!(areas.take_landing(), Some(TabArea::Left));
        assert_eq!(areas.take_landing(), None);
    }

    #[test]
    fn the_chat_that_had_the_keyboard_comes_forward_unless_the_user_went_on() {
        let place = SavedChatPlace {
            session: "5f0c".into(),
            area: TabArea::Center,
            shown: true,
            pinned: false,
        };
        let mut areas = TabAreas::default();
        areas.restore(TabArea::Center, AreaWidths::default(), vec![place.clone()]);
        areas.take_chat("5f0c");
        assert_eq!(areas.take_returned().as_deref(), Some("5f0c"));
        assert_eq!(areas.take_returned(), None);
        areas.restore(TabArea::Center, AreaWidths::default(), vec![place.clone()]);
        areas.touch();
        areas.take_chat("5f0c");
        assert_eq!(areas.take_returned(), None);
        // In another area it only comes into sight there.
        areas.restore(TabArea::Left, AreaWidths::default(), vec![place]);
        areas.take_chat("5f0c");
        assert_eq!(areas.take_returned(), None);
    }
}
