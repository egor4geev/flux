use gpui::{App, KeyBinding, actions};

use crate::plugins::ui::settings::with_open_page;

/// The page: ⇥ / ⇧⇥ between its fields.
pub(in crate::plugins::ui::settings) const PAGE_CONTEXT: &str = "PluginSettingsPage";

/// A multi-line field: ↵ is a new line.
pub(in crate::plugins::ui::settings) const LINES_CONTEXT: &str = "PluginSettingsLines";

/// A record's card: ⌥⇧↑ / ⌥⇧↓ move it.
pub(in crate::plugins::ui::settings) const RECORD_CONTEXT: &str = "PluginSettingsRecord";

// The records of a `records` setting and the page's keyboard (API 0.3). The record actions act on
// the record that has the keyboard; without one (a scenario's `action:` step) — on the open page's
// first `records` setting: AddRecord adds to it, ToggleRecord opens its first card, the others
// take its last card; NextField focuses the page's first field.
actions!(
    plugin_settings,
    [
        AddRecord,
        RemoveRecord,
        MoveRecordUp,
        MoveRecordDown,
        ToggleRecord,
        NextField,
        PreviousField,
        NewLine,
    ]
);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("tab", NextField, Some(PAGE_CONTEXT)),
            KeyBinding::new("shift-tab", PreviousField, Some(PAGE_CONTEXT)),
            KeyBinding::new("enter", NewLine, Some(LINES_CONTEXT)),
            KeyBinding::new("alt-shift-up", MoveRecordUp, Some(RECORD_CONTEXT)),
            KeyBinding::new("alt-shift-down", MoveRecordDown, Some(RECORD_CONTEXT)),
        ],
    );
    // Without the keyboard in the page, the record actions still reach the open one.
    cx.on_action(|_: &AddRecord, cx| {
        with_open_page(cx, |page, window, cx| page.add_record_action(window, cx))
    });
    cx.on_action(|_: &RemoveRecord, cx| {
        with_open_page(cx, |page, window, cx| page.remove_record_action(window, cx))
    });
    cx.on_action(|_: &MoveRecordUp, cx| {
        with_open_page(cx, |page, window, cx| {
            page.move_record_action(-1, window, cx)
        })
    });
    cx.on_action(|_: &MoveRecordDown, cx| {
        with_open_page(cx, |page, window, cx| {
            page.move_record_action(1, window, cx)
        })
    });
    cx.on_action(|_: &ToggleRecord, cx| {
        with_open_page(cx, |page, window, cx| page.toggle_record_action(window, cx))
    });
    // ⇥ with the keyboard outside the page (a scenario's step): its first field.
    cx.on_action(|_: &NextField, cx| {
        with_open_page(cx, |page, window, cx| page.focus_step(true, window, cx))
    });
}
