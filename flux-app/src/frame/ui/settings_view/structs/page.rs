use gpui::{App, Context, SharedString, Window};

use crate::base::params::{Extra, Param};
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Badge, Body, PageIcon, SettingsView};

/// A page of Settings, as its own file declares it (`page()` in `implementations/<page>.rs`; the list
/// is in `implementations/pages.rs`). The sidebar, the search, the changed parameters and the window
/// are all built from it.
#[derive(Clone)]
pub(in crate::frame::ui::settings_view) struct Page {
    pub(in crate::frame::ui::settings_view) section: Section,
    pub(in crate::frame::ui::settings_view) group: Group,
    pub(in crate::frame::ui::settings_view) title: SharedString,
    pub(in crate::frame::ui::settings_view) icon: PageIcon,
    /// What its row in the sidebar says beside the name.
    pub(in crate::frame::ui::settings_view) badge: fn(&App) -> Option<Badge>,
    /// Listed under this page in the sidebar.
    pub(in crate::frame::ui::settings_view) parent: Option<Section>,
    /// What it is about, in a sentence (may be empty). With it the window draws the page's name, this
    /// sentence and Reset Section; without it (`None`) the page begins with a header of its own.
    pub(in crate::frame::ui::settings_view) lead: Option<SharedString>,
    /// Its column is wider than others': tables, cards.
    pub(in crate::frame::ui::settings_view) wide: bool,
    /// It scrolls its parts itself and takes the whole window (the plugin manager).
    pub(in crate::frame::ui::settings_view) whole: bool,
    /// Its parameters as they are now, in the page's order; those that make no sense now are left out.
    pub(in crate::frame::ui::settings_view) params: fn(&SettingsView, &Section, &App) -> Vec<Param>,
    /// What else the search finds on it.
    pub(in crate::frame::ui::settings_view) extras: fn(&SettingsView, &Section, &App) -> Vec<Extra>,
    /// The page was opened by a click or a link: it goes to [`SettingsView::target`], fills and
    /// focuses its fields.
    pub(in crate::frame::ui::settings_view) opened:
        fn(&mut SettingsView, &Section, &mut Window, &mut Context<SettingsView>),
    pub(in crate::frame::ui::settings_view) body: Body,
}
