use flux_plugin::catalog::Category;
use gpui::{Entity, FocusHandle, SharedString, Subscription};

use crate::PluginStore;
use crate::base::input::TextInput;
use crate::model::catalog::Tab;

/// The Marketplace tab of Settings → Plugins.
pub struct PluginCatalog {
    pub(in crate::ui::catalog) plugins: Entity<PluginStore>,

    pub(in crate::ui::catalog) search: Entity<TextInput>,
    pub(in crate::ui::catalog) category: Option<Category>,
    pub(in crate::ui::catalog) selected: Option<SharedString>,
    /// A narrow window shows the card of the selected plugin in the place of the list.
    pub(in crate::ui::catalog) opened: bool,
    pub(in crate::ui::catalog) tab: Tab,
    /// A scenario's plugin to install once the catalog has it (`FLUX_SCENARIO_CATALOG_INSTALL`).
    #[cfg(feature = "scenario")]
    pub(in crate::ui::catalog) scenario_install: Option<String>,
    pub(in crate::ui::catalog) focus_handle: FocusHandle,
    pub(in crate::ui::catalog) _subscriptions: Vec<Subscription>,
}
