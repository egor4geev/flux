use std::rc::Rc;

use flux_plugin::log::LogLine;
use gpui::{Entity, FocusHandle, SharedString, Subscription, UniformListScrollHandle};

use crate::PluginStore;
use crate::base::components::Segments;
use crate::base::input::TextInput;
use crate::catalog::PluginCatalog;
use crate::model::manager::{Page, Tab};
use crate::ui::manager::OpenMenu;

/// The Plugins page of Settings.
pub struct PluginManager {
    pub(in crate::ui::manager) plugins: Entity<PluginStore>,

    /// Marketplace or Installed.
    pub(in crate::ui::manager) page: Page,
    /// The places of the page's two names, for the pill under the chosen one.
    pub(in crate::ui::manager) segments: Rc<Segments>,
    /// The Marketplace, made when first shown.
    pub(in crate::ui::manager) catalog: Option<Entity<PluginCatalog>>,
    pub(in crate::ui::manager) search: Entity<TextInput>,
    /// The plugin shown on the right, by id.
    pub(in crate::ui::manager) selected: Option<SharedString>,
    /// A narrow window shows the card of the selected plugin in the place of the list.
    pub(in crate::ui::manager) opened: bool,
    pub(in crate::ui::manager) tab: Tab,
    /// The lines of the shown log, for its list; new ones scroll it to the bottom.
    pub(in crate::ui::manager) log_lines: Vec<LogLine>,
    pub(in crate::ui::manager) log_scroll: UniformListScrollHandle,
    /// The gear menu.
    pub(in crate::ui::manager) menu: Option<OpenMenu>,
    pub(in crate::ui::manager) focus_handle: FocusHandle,
    pub(in crate::ui::manager) _subscriptions: Vec<Subscription>,
}
