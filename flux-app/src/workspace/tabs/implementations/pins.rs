//! Pinned tabs: first in their area, left alone by the commands that close several tabs.

use gpui::{Context, EntityId};

use crate::workspace::areas::TabArea;
use crate::workspace::tabs::Closable;
use crate::workspace::{Tab, Workspace};

/// The order of the window's tabs with the pinned ones first in each area: `order[new] == old`. The
/// places an area has in the list stay its own.
fn pinned_order(tabs: &[(TabArea, bool)]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..tabs.len()).collect();
    for area in [TabArea::Left, TabArea::Center, TabArea::Right] {
        let places: Vec<usize> = (0..tabs.len()).filter(|at| tabs[*at].0 == area).collect();
        let mut sorted = places.clone();
        sorted.sort_by_key(|at| !tabs[*at].1);
        for (place, tab) in places.into_iter().zip(sorted) {
            order[place] = tab;
        }
    }
    order
}

/// Where a tab dropped at `place` of a strip with `pins` pinned tabs in front goes: a pinned one
/// stays among them, another one goes after them.
fn place_beside_pins(place: usize, pins: usize, pinned: bool) -> usize {
    match pinned {
        true => place.min(pins),
        false => place.max(pins),
    }
}

/// What the commands close in a `strip` whose tab `active` is the active one; `pinned` — by the
/// tab's place in the window's list.
fn closable(strip: &[usize], active: usize, pinned: impl Fn(usize) -> bool) -> Closable {
    let all: Vec<usize> = strip.iter().copied().filter(|tab| !pinned(*tab)).collect();
    let after = strip.iter().skip_while(|tab| **tab != active).skip(1);
    Closable {
        others: all.iter().copied().filter(|tab| *tab != active).collect(),
        to_the_right: after.copied().filter(|tab| !pinned(*tab)).collect(),
        all,
    }
}

impl Workspace {
    /// Puts the pinned tabs first in their areas; the active tab stays the active one. Where the
    /// tab `follow` stands after it.
    pub(in crate::workspace) fn pins_first(&mut self, follow: Option<usize>) -> Option<usize> {
        let marks: Vec<(TabArea, bool)> =
            self.tabs.iter().map(|tab| (tab.area, tab.pinned)).collect();
        let order = pinned_order(&marks);
        if order.iter().enumerate().all(|(new, old)| new == *old) {
            return follow;
        }
        let place = |old: usize| order.iter().position(|tab| *tab == old);
        let follow = follow.map(|old| place(old).unwrap_or(old));
        self.active = place(self.active).unwrap_or(self.active);
        let mut tabs: Vec<Option<Tab>> = self.tabs.drain(..).map(Some).collect();
        self.tabs
            .extend(order.iter().filter_map(|old| tabs[*old].take()));
        follow
    }

    /// Pins a tab, or lets it go.
    pub(in crate::workspace) fn set_pinned(
        &mut self,
        id: EntityId,
        pinned: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.index_of_item(id) else {
            return;
        };
        self.tabs[index].pinned = pinned;
        self.pins_first(None);
        // The active tab may have gone to the other end of a scrolled strip.
        self.reveal_in_strip(self.active);
        cx.notify();
    }

    /// Pins the active tab, or lets it go.
    pub(in crate::workspace) fn pin_active(&mut self, pinned: bool, cx: &mut Context<Self>) {
        if let Some(item) = self.active_item() {
            self.set_pinned(item.entity_id(), pinned, cx);
        }
    }

    /// Whether the tab of `id` is pinned.
    pub(in crate::workspace) fn is_pinned(&self, id: EntityId) -> bool {
        self.tabs
            .iter()
            .any(|tab| tab.pinned && tab.item.entity_id() == id)
    }

    /// What the commands close in the strip with the keyboard.
    pub(in crate::workspace) fn closable(&self) -> Closable {
        closable(&self.focused_strip(), self.active, |tab| {
            self.tabs[tab].pinned
        })
    }

    /// The place in a strip a dragged tab (`from` in the window's list; none — a file of the tree)
    /// may land at: the pinned ones stay in front. A folded strip has the pins of several areas:
    /// there they are put in front after the drop.
    pub(in crate::workspace) fn drop_place(
        &self,
        area: TabArea,
        from: Option<usize>,
        place: usize,
    ) -> usize {
        if self.areas.folded() {
            return place;
        }
        let strip = self.areas.strip(&self.tab_places(), area);
        let pins = strip.iter().filter(|tab| self.tabs[**tab].pinned).count();
        place_beside_pins(place, pins, from.is_some_and(|from| self.tabs[from].pinned))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_tabs_stand_first_in_their_own_area() {
        use TabArea::{Center, Left};
        let tabs = [
            (Center, false),
            (Left, false),
            (Center, true),
            (Left, true),
            (Center, false),
            (Center, true),
        ];
        // The center has the places 0, 2, 4, 5; the left area — 1 and 3.
        assert_eq!(pinned_order(&tabs), [2, 3, 5, 1, 0, 4]);
        assert_eq!(pinned_order(&[(Center, true), (Center, false)]), [0, 1]);
        assert_eq!(pinned_order(&[]), Vec::<usize>::new());
    }

    #[test]
    fn a_dragged_tab_stays_on_its_side_of_the_pins() {
        assert_eq!(place_beside_pins(0, 2, false), 2);
        assert_eq!(place_beside_pins(3, 2, false), 3);
        assert_eq!(place_beside_pins(0, 2, true), 0);
        assert_eq!(place_beside_pins(4, 2, true), 2);
        assert_eq!(place_beside_pins(1, 0, false), 1);
    }

    #[test]
    fn closing_several_tabs_leaves_the_pinned_ones() {
        let strip = [4, 0, 2, 3];
        let pinned = |tab: usize| tab == 4 || tab == 3;
        let from_middle = closable(&strip, 0, pinned);
        assert_eq!(from_middle.others, [2]);
        assert_eq!(from_middle.to_the_right, [2]);
        assert_eq!(from_middle.all, [0, 2]);
        // A pinned tab is no obstacle to closing the rest.
        let from_pinned = closable(&strip, 4, pinned);
        assert_eq!(from_pinned.others, [0, 2]);
        let last = closable(&strip, 3, |_| true);
        assert!(last.others.is_empty() && last.to_the_right.is_empty() && last.all.is_empty());
    }
}
