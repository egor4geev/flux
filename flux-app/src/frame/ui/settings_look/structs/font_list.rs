use gpui::SharedString;

use crate::frame::ui::settings_look::FontKind;

/// The installed fonts to choose from, with a search: the first row is the font Flux takes by itself.
pub(in crate::frame::ui::settings_look) struct FontList {
    pub(in crate::frame::ui::settings_look) kind: FontKind,
    pub(in crate::frame::ui::settings_look) families: Vec<SharedString>,
    /// The rows that answer the search; `None` — the font Flux takes by itself.
    pub(in crate::frame::ui::settings_look) found: Vec<Option<SharedString>>,
}
