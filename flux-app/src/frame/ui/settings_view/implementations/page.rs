use gpui::{App, Context, SharedString, Window};

use crate::base::params::{Extra, Param};
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Badge, Body, Page, PageIcon, SettingsView};

impl Page {
    pub(in crate::frame::ui::settings_view) fn new(
        section: Section,
        group: Group,
        title: impl Into<SharedString>,
        icon: PageIcon,
        body: Body,
    ) -> Self {
        Self {
            section,
            group,
            title: title.into(),
            icon,
            badge: |_| None,
            parent: None,
            lead: None,
            wide: false,
            whole: false,
            params: |_, _, _| Vec::new(),
            extras: |_, _, _| Vec::new(),
            opened: |_, _, _, _| {},
            body,
        }
    }

    /// What its row in the sidebar says beside the name: something waits for the user there.
    pub(in crate::frame::ui::settings_view) fn badge(
        mut self,
        badge: fn(&App) -> Option<Badge>,
    ) -> Self {
        self.badge = badge;
        self
    }

    /// Listed under another page.
    pub(in crate::frame::ui::settings_view) fn parent(mut self, parent: Section) -> Self {
        self.parent = Some(parent);
        self
    }

    /// The window draws its name and this sentence about it (may be empty), and Reset Section.
    pub(in crate::frame::ui::settings_view) fn lead(
        mut self,
        lead: impl Into<SharedString>,
    ) -> Self {
        self.lead = Some(lead.into());
        self
    }

    /// Its column is wider: tables, cards.
    pub(in crate::frame::ui::settings_view) fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    /// It takes the whole window and scrolls its parts itself.
    pub(in crate::frame::ui::settings_view) fn whole(mut self) -> Self {
        self.whole = true;
        self
    }

    /// Its parameters: the rows, the search, the changed ones and the reset are made of them.
    pub(in crate::frame::ui::settings_view) fn params(
        mut self,
        params: fn(&SettingsView, &Section, &App) -> Vec<Param>,
    ) -> Self {
        self.params = params;
        self
    }

    /// What else the search finds on it.
    pub(in crate::frame::ui::settings_view) fn extras(
        mut self,
        extras: fn(&SettingsView, &Section, &App) -> Vec<Extra>,
    ) -> Self {
        self.extras = extras;
        self
    }

    /// What it does when it is opened by a click or a link.
    pub(in crate::frame::ui::settings_view) fn opened(
        mut self,
        opened: fn(&mut SettingsView, &Section, &mut Window, &mut Context<SettingsView>),
    ) -> Self {
        self.opened = opened;
        self
    }
}
