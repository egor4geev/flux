//! The pages of Settings in the sidebar's order. Each one is declared in its own file: here is only the
//! list, and what is common to them.

use gpui::prelude::*;
use gpui::{AnyView, App, Context, Entity, Window};

use crate::frame::model::settings_view::Section;
use crate::frame::ui::settings_view::implementations::{
    about, agents, appearance, diagnostics, editor, interface, landscape, language_servers, memory,
    notifications, panels, plugins, system, updates, version_control,
};
use crate::frame::ui::settings_view::{Body, Page, SettingsView};

impl SettingsView {
    /// The pages there are now: an agent's and a plugin's come and go.
    pub(super) fn pages(&self, cx: &App) -> Vec<Page> {
        let mut pages = vec![
            system::page(),
            system::language_page(),
            appearance::page(),
            landscape::page(),
            interface::page(),
            interface::file_icons_page(),
            panels::page(),
            notifications::page(),
            agents::page(),
        ];
        pages.extend(agents::agent_pages(cx));
        pages.extend([
            editor::page(),
            language_servers::page(),
            version_control::page(),
            plugins::page(),
        ]);
        pages.extend(plugins::plugin_pages(self, cx));
        pages.extend([
            updates::page(),
            about::page(),
            memory::page(),
            diagnostics::page(),
        ]);
        pages
    }

    /// The page `section`; a plugin's that is off or gone has none.
    pub(super) fn page(&self, section: &Section, cx: &App) -> Option<Page> {
        self.pages(cx)
            .into_iter()
            .find(|page| page.section == *section)
    }

    /// The page's own view, made the first time.
    pub(super) fn page_view(
        &mut self,
        page: &Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyView> {
        let Body::View { make, .. } = page.body else {
            return None;
        };
        if let Some(view) = self.views.get(&page.section) {
            return Some(view.clone());
        }
        let view = make(self, &page.section, window, cx);
        self.views.insert(page.section.clone(), view.clone());
        Some(view)
    }

    /// The open page's own view comes into sight or leaves it.
    pub(super) fn set_in_sight(&self, in_sight: bool, cx: &mut Context<Self>) {
        let Some(view) = self.views.get(&self.section) else {
            return;
        };
        if let Some(Body::View { shown, .. }) = self.page(&self.section, cx).map(|page| page.body) {
            shown(view, in_sight, cx);
        }
    }
}

/// The view of a page as the type its page made it with.
pub(super) fn view_as<T: Render>(view: &AnyView) -> Option<Entity<T>> {
    view.clone().downcast().ok()
}
