use std::path::PathBuf;

use gpui::{App, Context, EntityId, Focusable, Window};

use crate::i18n::tr;
use crate::media::image_view::ImageSource;
use crate::project::state::SavedChatPlace;
use crate::workspace::areas::{TabArea, TabAreas};
use crate::workspace::enums::source::Source;
use crate::workspace::tabs::TabLook;
use crate::workspace::{Tab, TabItem, Workspace, read_document};

impl Workspace {
    /// The window's tabs as the areas know them: the item and its area, in order.
    pub(in crate::workspace) fn tab_places(&self) -> Vec<(EntityId, TabArea)> {
        let place = |tab: &Tab| (tab.item.entity_id(), tab.area);
        self.tabs.iter().map(place).collect()
    }

    /// The place in [`Workspace::tabs`] of the tab in sight in the area with the keyboard.
    pub(in crate::workspace) fn focused_tab(&self) -> Option<usize> {
        self.areas
            .shown_in(&self.tab_places(), self.areas.focused())
    }

    /// The places of the tabs in the strip with the keyboard, in its order: what the commands that
    /// go along the tabs, or close them, see.
    pub(in crate::workspace) fn focused_strip(&self) -> Vec<usize> {
        self.areas.strip(&self.tab_places(), self.areas.focused())
    }

    /// Where the chats stand, for the project's state: those out of the center, in sight, or pinned.
    pub(in crate::workspace) fn chat_places(&self, cx: &App) -> Vec<SavedChatPlace> {
        let place = |tab: &Tab| {
            let session = tab.item.claude()?.read(cx).session().read(cx);
            let shown = self.areas.is_shown(tab.area, tab.item.entity_id());
            (shown || tab.pinned || tab.area != TabArea::Center).then_some(SavedChatPlace {
                session: session.session_id()?.to_string(),
                area: tab.area,
                shown,
                pinned: tab.pinned,
            })
        };
        self.tabs.iter().filter_map(place).collect()
    }

    /// The areas in sight, from left to right.
    pub(in crate::workspace) fn open_areas(&self) -> Vec<TabArea> {
        TabAreas::open(&self.tab_places())
    }

    /// How the tab at `index` looks in its strip.
    pub(in crate::workspace) fn tab_look(&self, index: usize) -> TabLook {
        let shown = |tab: &Tab| self.areas.in_view(tab.area, tab.item.entity_id());
        match self.tabs.get(index) {
            Some(_) if index == self.active => TabLook::Active,
            Some(tab) if shown(tab) => TabLook::Shown,
            _ => TabLook::Behind,
        }
    }

    // --- Moving tabs ---

    /// The tab at `index` moves to another area, next to the one in sight there, and takes its
    /// place with the keyboard.
    pub(in crate::workspace) fn move_to_area(
        &mut self,
        index: usize,
        area: TabArea,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let places = self.tab_places();
        if places.get(index).is_none_or(|place| place.1 == area) {
            return;
        }
        let to = self.areas.landing_place(&places, area, None);
        self.areas.land_in(area);
        self.move_tab(index, to, window, cx);
        self.explain_folded(area, cx);
    }

    /// In a narrow window a tab moved to a side seems to stay: the status bar says why.
    fn explain_folded(&mut self, area: TabArea, cx: &mut Context<Self>) {
        if self.areas.folded() && area != TabArea::Center {
            let message = tr("The areas will stand side by side once the window is wider");
            self.show_message(message.into(), cx);
        }
    }

    /// A side area closes: its tabs go to the center, in their order, and the one in sight stays
    /// so.
    pub(in crate::workspace::areas) fn close_area(
        &mut self,
        area: TabArea,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let places = self.tab_places();
        let Some(shown) = self.areas.shown_in(&places, area) else {
            return;
        };
        let shown = places[shown].0;
        for index in TabAreas::tabs_of(&places, area) {
            self.tabs[index].area = TabArea::Center;
        }
        if let Some(index) = self.index_of_item(shown) {
            self.activate(index, window, cx);
        }
    }

    pub(in crate::workspace) fn index_of_item(&self, id: EntityId) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.item.entity_id() == id)
    }

    /// Opens a file in an area, at `to` among the tabs (by default next to the one in sight there);
    /// one that is open already moves there.
    pub(in crate::workspace) fn open_in_area(
        &mut self,
        path: PathBuf,
        area: TabArea,
        to: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(from) = self.index_of_path(&path, cx) {
            let to = to.unwrap_or_else(|| {
                let places = self.tab_places();
                self.areas.landing_place(&places, area, None)
            });
            // Next to itself is where it is.
            if self.tabs[from].area == area && to == from + 1 {
                return self.activate(from, window, cx);
            }
            self.areas.land_in(area);
            self.move_tab(from, to, window, cx);
            return self.explain_folded(area, cx);
        }
        if self.shows_as_image(&path, cx) {
            self.areas.land_in(area);
            self.open_image(ImageSource::File(path), true, window, cx);
            return self.landed(to, area, window, cx);
        }
        self.loading += 1;
        let read = cx
            .background_executor()
            .spawn(async move { read_document(path) });
        cx.spawn_in(window, async move |this, cx| {
            let result = read.await;
            this.update_in(cx, |this, window, cx| {
                this.loading -= 1;
                let opened = result.is_ok();
                this.areas.land_in(area);
                this.finish_open(vec![result], Source::Dialog, window, cx);
                if opened {
                    this.landed(to, area, window, cx);
                }
                this.areas.take_landing();
            })
            .ok();
        })
        .detach();
    }

    /// The tab just opened goes to the place it was dropped at (an insertion point from before it
    /// opened).
    fn landed(
        &mut self,
        to: Option<usize>,
        area: TabArea,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(to) = to {
            let from = self.active;
            self.move_tab(from, to + usize::from(to >= from), window, cx);
        }
        self.explain_folded(area, cx);
    }

    // --- The keyboard ---

    /// The area with the pointer or the focus becomes the one with the keyboard: its tab is the
    /// active one. `focus` — the keyboard goes into the tab; a focus already there stays.
    pub(in crate::workspace) fn enter_area(
        &mut self,
        area: TabArea,
        focus: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if area == self.areas.focused() || self.areas.folded() {
            return;
        }
        self.areas.touch();
        match self.areas.shown_in(&self.tab_places(), area) {
            Some(index) => self.select_tab(index, focus, window, cx),
            None => {
                self.areas.focus_empty(area);
                self.select_none(window, cx);
            }
        }
    }

    /// ⌥⇥ / ⌥⇧⇥: the next area to the right or to the left, wrapping around; from a tool window —
    /// back to the active one. `false` — there is no other area.
    pub(in crate::workspace::areas) fn step_area(
        &mut self,
        step: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(area) = self.areas.neighbor(&self.tab_places(), step) else {
            return false;
        };
        if self.active_item().is_some() && !self.typing_in_active_tab(window, cx) {
            self.focus_active(window, cx);
        } else {
            self.enter_area(area, true, window, cx);
        }
        cx.notify();
        true
    }

    /// The focus came into the tab of another area by itself (a command, a card's answer, the find
    /// bar's Esc): that area has the keyboard now. Called as the window draws — a change of focus
    /// draws it.
    pub(in crate::workspace) fn follow_focus(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.areas.folded() || self.covered() {
            return;
        }
        // A file and its changes side by side share the editor: the focus is in both tabs, and the
        // active one keeps it.
        let in_active = self.active_item();
        if in_active.is_some_and(|item| item.contains_focused(window, cx)) {
            return;
        }
        let places = self.tab_places();
        let entered = TabAreas::open(&places).into_iter().find(|area| {
            *area != self.areas.focused()
                && self
                    .areas
                    .shown_in(&places, *area)
                    .is_some_and(|index| self.tabs[index].item.contains_focused(window, cx))
        });
        if let Some(area) = entered {
            cx.defer_in(window, move |this, window, cx| {
                this.enter_area(area, false, window, cx)
            });
        }
    }

    /// Plugins' windows or files' changes are back, and none of them had the keyboard: the tab that
    /// comes forward all the same. In a window that was empty — the one it starts with; else the one
    /// now in sight in the area with the keyboard, where another tab stood in for it.
    pub(in crate::workspace) fn come_into_sight(&self, was_empty: bool) -> Option<usize> {
        if was_empty {
            return self.areas.starting_tab(&self.tab_places(), 0);
        }
        self.focused_tab().filter(|index| *index != self.active)
    }

    /// The chat that had the keyboard at the last quit is back, after the documents: it comes
    /// forward, unless the user went on meanwhile.
    pub(in crate::workspace) fn return_to_chat(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.areas.take_returned() else {
            return;
        };
        cx.defer_in(window, move |this, window, cx| {
            let index = this.tabs.iter().position(|tab| {
                tab.item.claude().is_some_and(|chat| {
                    chat.read(cx).session().read(cx).session_id() == Some(session.as_str())
                })
            });
            if let Some(index) = index.filter(|_| this.areas.untouched()) {
                this.activate_unless_covered(index, window, cx);
            }
        });
    }

    /// The plugins' tabs in sight in every area: their windows are drawn and their plugins hear it.
    /// Called as the window draws: an area opens, folds, or is uncovered.
    pub(in crate::workspace) fn sync_areas_in_sight(&mut self, cx: &mut Context<Self>) {
        let covered = self.covered();
        let mut in_sight = Vec::new();
        let mut changed = false;
        for tab in &self.tabs {
            let TabItem::Plugin(key, view) = &tab.item else {
                continue;
            };
            let shown = !covered && self.areas.in_view(tab.area, tab.item.entity_id());
            if view.read(cx).is_visible() != shown {
                view.update(cx, |view, cx| view.set_visible(shown, cx));
                changed = true;
            }
            in_sight.push((*key, shown));
        }
        if changed {
            self.plugins
                .update(cx, |store, _| store.tabs_in_sight(&in_sight));
        }
    }

    /// Shows a tab's file in the project's tree, with the keyboard there.
    pub(in crate::workspace::areas) fn show_in_tree(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(path), Some(panel)) = (self.active_path(cx), self.tree_panel()) else {
            return;
        };
        self.uncover(window, cx);
        self.left.uncover_tree();
        self.left.set_tree(true);
        panel.update(cx, |panel, cx| panel.reveal(&path, cx));
        self.revealed = Some(path);
        window.focus(&panel.focus_handle(cx));
        cx.notify();
    }
}
