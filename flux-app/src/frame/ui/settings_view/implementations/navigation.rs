//! Going from page to page: a click, the arrows, a link to a place, the search and the way back from it.

use gpui::{
    App, Context, DismissEvent, Focusable as _, ScrollHandle, SharedString, Window, point, px,
};

use crate::base::params::{self, Query};
use crate::frame::model::settings_view::{Hit, NavRow, Section, next_page};
use crate::frame::ui::settings_view::{
    Dismiss, Find, FoldGroup, NextRow, OpenRow, PreviousRow, Remembered, SettingsView, UnfoldGroup,
};

impl SettingsView {
    /// Shows a page; one with a view of its own gets it when first shown. A plugin's page that is gone
    /// leaves the plugin manager. The page comes in at its top.
    pub(super) fn select(&mut self, section: Section, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self
            .page(&section, cx)
            .or_else(|| self.page(&Section::Plugins, cx))
        else {
            return;
        };
        let other = page.section != self.section;
        if other {
            self.show_page(false, cx);
            self.scrolls.remove(&page.section);
        }
        self.section = page.section.clone();
        let remembered = cx.default_global::<Remembered>();
        remembered.section = Some(page.section.clone());
        remembered.folded.remove(&page.group);
        self.page_view(&page, window, cx);
        self.show_page(!self.covered(), cx);
        // The focus leaves a field of the page that goes away (Esc must still close).
        if other && !self.search.focus_handle(cx).is_focused(window) {
            window.focus(&self.nav_focus);
        }
        (page.opened)(self, &page.section, window, cx);
        // The row comes into view (About from the menu, a plugin's page from the Plugins page).
        self.reveal = true;
        cx.notify();
    }

    /// Opens a page from wherever the window is, at the place `target` if there is one: it scrolls into
    /// view, flashes, and its control takes the focus.
    pub(super) fn go(
        &mut self,
        section: Section,
        target: Option<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.only_changed = false;
        self.forget_query(cx);
        self.target = target.clone();
        self.select(section, window, cx);
        window.focus(&self.nav_focus);
        if let Some(target) = target {
            let scroll = self.page_scroll(&self.section.clone());
            params::lead_to(target, &scroll, window, cx);
        }
    }

    /// Where the page is scrolled to: kept while the search or the changed parameters cover it.
    pub(super) fn page_scroll(&mut self, section: &Section) -> ScrollHandle {
        self.scrolls.entry(section.clone()).or_default().clone()
    }

    /// The found or the changed parameters are shown instead of the page.
    pub(super) fn covered(&self) -> bool {
        !self.query.is_empty() || self.only_changed
    }

    /// Settings closed: what the page does only in sight stops.
    pub(crate) fn closed(&mut self, cx: &mut Context<Self>) {
        self.show_page(false, cx);
    }

    /// Tells the page's own view whether it is in sight, when that changes.
    fn show_page(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.shown != shown {
            self.shown = shown;
            self.set_in_sight(shown, cx);
        }
    }

    /// The text of the search changed.
    pub(super) fn searched(&mut self, cx: &mut Context<Self>) {
        let query = Query::new(&self.search.read(cx).text());
        if query == self.query {
            return;
        }
        self.query = query;
        self.chosen = 0;
        self.list_scroll.set_offset(point(px(0.), px(0.)));
        self.show_page(!self.covered(), cx);
        cx.notify();
    }

    /// The changed parameters instead of the page, or the page again; the search gives way to them.
    pub(super) fn toggle_changed(&mut self, cx: &mut Context<Self>) {
        self.only_changed = !self.only_changed;
        self.forget_query(cx);
        self.list_scroll.set_offset(point(px(0.), px(0.)));
        self.show_page(!self.covered(), cx);
        cx.notify();
    }

    fn forget_query(&mut self, cx: &mut Context<Self>) {
        self.query = Query::default();
        self.search.update(cx, |search, cx| search.set_text("", cx));
    }

    pub(super) fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |search, cx| search.set_text("", cx));
        window.focus(&self.search.focus_handle(cx));
    }

    /// Esc: first the search goes, then the window.
    pub(super) fn dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.read(cx).is_empty() {
            cx.emit(DismissEvent);
        } else {
            self.clear_search(window, cx);
        }
    }

    pub(super) fn find(&mut self, _: &Find, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.search.focus_handle(cx));
        self.search.update(cx, |search, cx| search.select_all(cx));
    }

    pub(super) fn next_row(&mut self, _: &NextRow, window: &mut Window, cx: &mut Context<Self>) {
        self.step(true, window, cx);
    }

    pub(super) fn previous_row(
        &mut self,
        _: &PreviousRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step(false, window, cx);
    }

    /// ↑ and ↓: through the answers of the search, otherwise through the pages.
    fn step(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.query.is_empty() {
            let count = self
                .findings(cx)
                .iter()
                .map(|(_, finding)| finding.hits.len())
                .sum::<usize>();
            let next = if down {
                self.chosen + 1
            } else {
                self.chosen.saturating_sub(1)
            };
            self.chosen = next.min(count.saturating_sub(1));
            self.follow_chosen.set(true);
            return cx.notify();
        }
        let pages = self.pages(cx);
        let from = pages.iter().position(|page| page.section == self.section);
        let next = next_page(&self.nav_rows(&pages, None, cx), from.unwrap_or(0), down);
        if let Some(next) = next {
            self.only_changed = false;
            self.select(pages[next].section.clone(), window, cx);
        }
    }

    /// ↵: the chosen answer of the search is shown on its page.
    pub(super) fn open_row(&mut self, _: &OpenRow, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self
            .findings(cx)
            .into_iter()
            .flat_map(|(page, finding)| {
                let hits = finding.hits.into_iter();
                hits.map(move |hit| (page.section.clone(), hit))
            })
            .nth(self.chosen);
        if let Some((section, hit)) = chosen {
            self.go(section, place_of(&hit), window, cx);
        }
    }

    pub(super) fn fold_group(&mut self, _: &FoldGroup, _: &mut Window, cx: &mut Context<Self>) {
        self.fold(true, cx);
    }

    pub(super) fn unfold_group(&mut self, _: &UnfoldGroup, _: &mut Window, cx: &mut Context<Self>) {
        self.fold(false, cx);
    }

    /// ← and → fold and unfold the group of the open page.
    fn fold(&mut self, folded: bool, cx: &mut Context<Self>) {
        let Some(page) = self.page(&self.section, cx) else {
            return;
        };
        if self.query.is_empty() {
            let remembered = cx.default_global::<Remembered>();
            if folded {
                remembered.folded.insert(page.group);
            } else {
                remembered.folded.remove(&page.group);
            }
            cx.notify();
        }
    }

    /// The sidebar's rows; `found` — the pages that answer the search.
    pub(super) fn nav_rows(
        &self,
        pages: &[crate::frame::ui::settings_view::Page],
        found: Option<&[Section]>,
        cx: &App,
    ) -> Vec<NavRow> {
        let remembered = cx.try_global::<Remembered>();
        crate::frame::model::settings_view::nav_rows(
            pages.iter().map(|page| {
                let listed = found.is_none_or(|found| found.contains(&page.section));
                (page.group, listed)
            }),
            |group| found.is_none() && remembered.is_some_and(|last| last.folded.contains(&group)),
        )
    }
}

/// The place on its page an answer leads to; the page itself has none.
pub(super) fn place_of(hit: &Hit) -> Option<SharedString> {
    match hit {
        Hit::Page => None,
        Hit::Param(param) => Some(param.id.clone()),
        Hit::Extra(extra) => Some(extra.id.clone()),
    }
}
