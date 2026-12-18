use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use flux_plugin::registry::PluginEntry;
use gpui::{Entity, SharedString, Subscription};

use crate::plugins::PluginStore;
use crate::plugins::ui::settings::Field;

/// The settings page of one plugin.
pub struct PluginSettingsPage {
    pub(in crate::plugins::ui::settings) plugin: SharedString,
    /// The plugin as it was when the page was made: the settings and their translations.
    pub(in crate::plugins::ui::settings) entry: Option<Arc<PluginEntry>>,
    pub(in crate::plugins::ui::settings) plugins: Entity<PluginStore>,
    pub(in crate::plugins::ui::settings) fields: Vec<Field>,
    /// Bumped by every change: a delayed notification goes out only if no newer change came.
    pub(in crate::plugins::ui::settings) generation: Rc<Cell<u64>>,
    /// The store: the plugin's status lines, the values it writes, whether it runs (buttons).
    pub(in crate::plugins::ui::settings) _subscription: Option<Subscription>,
    /// The ids of records' cards: unique on the page, so a card's elements stay with it when
    /// records move.
    pub(in crate::plugins::ui::settings) next_card: Cell<u64>,
    /// The cards' chevrons turning as the user opens and closes them, by (setting, card).
    pub(in crate::plugins::ui::settings) disclosure: crate::base::motion::Disclosure<(usize, u64)>,
    /// The page is shown in Settings: its blocks (API 0.5) are in sight.
    pub(in crate::plugins::ui::settings) in_sight: bool,
}
