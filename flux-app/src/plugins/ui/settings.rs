//! A plugin's page in Settings (stage 8, ADR-029): a form made from the `[[settings]]` of its
//! manifest — a switch, a text field, a number, a choice, a list of strings; values are kept in
//! `settings.json` under `plugins.settings.<id>`.
//!
//! A value equal to the manifest's default isn't stored (Reset brings a setting back to it). A
//! switch or a choice reaches the plugin at once (`settings-changed`); typed text a moment after
//! the typing stops, so a pattern being typed doesn't make a plugin redo its work at every key.
//!
//! API 0.3 (part 10.3) adds what a sign-in needs: a `section` — a heading with its description
//! over the settings that follow; a `secret` — a masked field whose value Flux keeps encrypted (the
//! plugin's secret of that key, `secrets.get`), never in `settings.json`; a `button` — runs one of
//! the plugin's commands (buttons in a row share a line); a `status` — a line the plugin writes
//! (`settings.set-status`: "Signed in as …", a spinner while it works). A value the plugin writes
//! itself (`settings.set`) shows at once.
//!
//! API 0.5 adds the plugin's own blocks at the top of the page, under its header: each window of
//! `location = "settings"` — its title as a heading, the view of the plugin's instance of this
//! Flux window at its own height (a list the plugin keeps itself: the accounts with their
//! buttons). Its clicks and fields reach the plugin as a window's do; the plugin hears
//! `tool-window-shown` when the page comes into sight and `tool-window-hidden` when it goes.
//!
//! And what a plugin's own actions need: `text` — several lines (a prompt, a template), growing
//! with the text; `records` — a list of records with the same fields (a name, a prompt, a mode, a
//! switch), a card each: collapsed to its name and what's switched on, added (the new one open,
//! its first field with the keyboard), moved (⌥⇧↑ / ⌥⇧↓), removed (asked first when something is
//! typed in it). ⇥ / ⇧⇥ go from field to field; ↵ in a multi-line field is a new line.

/// The enums, one per file.
mod enums {
    pub(super) mod field_state;
    pub(super) mod record_input;
}
/// The structs, one per file.
mod structs {
    pub(super) mod field;
    pub(super) mod lines;
    pub(super) mod plugin_settings_page;
    pub(super) mod record_card;
    pub(super) mod row;
    pub(super) mod secret;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod bindings;
    pub(super) mod controls;
    pub(super) mod open_page;
    mod plugin_settings_page;
    pub(super) mod records;
    mod secret;
    pub(super) mod validation;
}

use enums::field_state::FieldState;
use enums::record_input::RecordInput;
pub use implementations::bindings::init;
pub(crate) use implementations::bindings::{
    AddRecord, MoveRecordDown, MoveRecordUp, NewLine, NextField, PreviousField, RemoveRecord,
    ToggleRecord,
};
use implementations::bindings::{LINES_CONTEXT, PAGE_CONTEXT, RECORD_CONTEXT};
use implementations::controls::{busy_dot, fading_error, header, render_lines, tone_color};
use implementations::open_page::{OPEN_PAGE, with_open_page};
pub(crate) use implementations::open_page::{open, set_from_plugin};
use implementations::records::{input_focus, record_is_empty, record_name, records_value};
use implementations::validation::{parse_integer, read_error, save_error};
use structs::field::Field;
use structs::lines::Lines;
pub use structs::plugin_settings_page::PluginSettingsPage;
use structs::record_card::RecordCard;
use structs::row::Row;
use structs::secret::Secret;
