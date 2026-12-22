use flux_plugin::api::picker::PickerItem;
use gpui::{SharedString, Task, WeakEntity};

use crate::PluginStore;
use crate::ui::picker::Row;

/// A plugin's picker: its items as rows — the groups' headings and the items.
pub struct PluginPicker {
    pub(in crate::ui::picker) store: WeakEntity<PluginStore>,
    pub(in crate::ui::picker) plugin: SharedString,
    pub(in crate::ui::picker) id: u64,
    pub(in crate::ui::picker) placeholder: SharedString,
    pub(in crate::ui::picker) searchable: bool,
    /// Opened under an element of a tool window: a dropdown's width.
    pub(in crate::ui::picker) under_element: bool,
    /// Waiting for its status bar item or element to be drawn: not seen until it is placed.
    pub(in crate::ui::picker) placing: bool,
    pub(in crate::ui::picker) live: bool,
    pub(in crate::ui::picker) empty_text: Option<SharedString>,
    pub(in crate::ui::picker) items: Vec<PickerItem>,
    pub(in crate::ui::picker) loading: bool,
    pub(in crate::ui::picker) rows: Vec<Row>,
    /// The query the rows are for.
    pub(in crate::ui::picker) query: String,
    /// The plugin has its answer.
    pub(in crate::ui::picker) answered: bool,
    /// The query waiting for the typing to rest (a live picker).
    pub(in crate::ui::picker) _query: Option<Task<()>>,
}
