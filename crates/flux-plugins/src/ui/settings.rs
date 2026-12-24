//! A plugin's page in Settings (stage 8, ADR-029): the `[[settings]]` of its manifest as the rows of
//! Settings ([`crate::base::params`]), so the search, the changed parameters and Reset know them too; values
//! are kept in `settings.json` under `plugins.settings.<id>`, without those equal to the manifest's.
//!
//! API 0.3 (part 10.3) adds what a sign-in needs: a `section` — a heading, its description under the
//! rows; a `secret` — a value Flux keeps encrypted (the plugin's secret of that key, `secrets.get`), never in
//! `settings.json`; a `button` — runs one of the plugin's commands (buttons in a row share a line); a
//! `status` — a line the plugin writes (`settings.set-status`: "Signed in as …", a dot while it works), with
//! the buttons next to it. A value the plugin writes itself (`settings.set`) shows at once.
//!
//! API 0.5 adds the plugin's own blocks at the top of the page: each window of `location = "settings"` —
//! its title as a heading, the view of the plugin's instance of this Flux window at its own height. Its
//! clicks and fields reach the plugin as a window's do; the plugin hears `tool-window-shown` when the page
//! comes into sight and `tool-window-hidden` when it goes.
//!
//! `records` — a list of records with the same fields (a name, a prompt, a mode, a switch), a card each:
//! collapsed to its name and what's switched on, added (the new one open, its first field with the
//! keyboard), moved (⌥⇧↑ / ⌥⇧↓), removed (asked first when something is typed in it). Their fields are the
//! same rows of Settings.

/// The structs, one per file.
mod structs {
    pub(super) mod plugin_settings_page;
    pub(super) mod record_card;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod bindings;
    pub(super) mod controls;
    pub(super) mod open_page;
    mod plugin_settings_page;
    mod record_view;
    mod records;
    mod status;
}

use implementations::bindings::RECORD_CONTEXT;
pub use implementations::bindings::init;
pub(crate) use implementations::bindings::{
    AddRecord, MoveRecordDown, MoveRecordUp, RemoveRecord, ToggleRecord,
};
use implementations::controls::{busy_dot, tone_color};
use implementations::open_page::{OPEN_PAGE, with_open_page};
pub use structs::plugin_settings_page::PluginSettingsPage;
use structs::record_card::RecordCard;
