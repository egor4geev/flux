use std::collections::HashMap;

use gpui::{Entity, ScrollHandle, SharedString, Subscription};

use crate::PluginStore;
use crate::base::motion::Disclosure;
use crate::ui::settings::RecordCard;

/// The settings page of one plugin. What is typed is kept by the rows; the page keeps only what its
/// records look like.
pub struct PluginSettingsPage {
    pub(in crate::ui::settings) plugin: SharedString,
    pub(in crate::ui::settings) plugins: Entity<PluginStore>,
    /// The cards of the `records` settings, by the setting's key.
    pub(in crate::ui::settings) cards: HashMap<String, Vec<RecordCard>>,
    /// The ids of records' cards: unique on the page, so a card's rows stay with it when records move.
    pub(in crate::ui::settings) next_card: u64,
    /// The cards' chevrons turning as the user opens and closes them.
    pub(in crate::ui::settings) disclosure: Disclosure<u64>,
    /// Where the page is scrolled: a new record comes into sight.
    pub(in crate::ui::settings) scroll: ScrollHandle,
    /// The page is shown in Settings: its blocks (API 0.5) are in sight.
    pub(in crate::ui::settings) in_sight: bool,
    /// The store: the plugin's status lines, the values it writes, whether it runs (buttons).
    pub(in crate::ui::settings) _subscription: Subscription,
}
