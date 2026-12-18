use flux_plugin::api::picker::PickerItem;
use gpui::{SharedString, Task, WeakEntity};

use crate::plugins::PluginStore;
use crate::plugins::ui::picker::Row;

/// A plugin's picker: its items as rows — the groups' headings and the items.
pub struct PluginPicker {
    pub(in crate::plugins::ui::picker) store: WeakEntity<PluginStore>,
    pub(in crate::plugins::ui::picker) plugin: SharedString,
    pub(in crate::plugins::ui::picker) id: u64,
    pub(in crate::plugins::ui::picker) placeholder: SharedString,
    pub(in crate::plugins::ui::picker) searchable: bool,
    /// Opened under an element of a tool window: a dropdown's width.
    pub(in crate::plugins::ui::picker) under_element: bool,
    /// Waiting for its status bar item or element to be drawn: not seen until it is placed.
    pub(in crate::plugins::ui::picker) placing: bool,
    pub(in crate::plugins::ui::picker) live: bool,
    pub(in crate::plugins::ui::picker) empty_text: Option<SharedString>,
    pub(in crate::plugins::ui::picker) items: Vec<PickerItem>,
    pub(in crate::plugins::ui::picker) loading: bool,
    pub(in crate::plugins::ui::picker) rows: Vec<Row>,
    /// The query the rows are for.
    pub(in crate::plugins::ui::picker) query: String,
    /// The plugin has its answer.
    pub(in crate::plugins::ui::picker) answered: bool,
    /// The query waiting for the typing to rest (a live picker).
    pub(in crate::plugins::ui::picker) _query: Option<Task<()>>,
}
