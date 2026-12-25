use gpui::{App, KeyBinding, actions};

use crate::ui::settings::with_open_page;

/// A record's card: ⌥⇧↑ / ⌥⇧↓ move it.
pub(in crate::ui::settings) const RECORD_CONTEXT: &str = "PluginSettingsRecord";

// The records of a `records` setting (API 0.3). The actions act on the record that has the keyboard;
// without one (a scenario's `action:` step) — on the open page's first `records` setting: AddRecord
// adds to it, ToggleRecord opens its first card, the others take its last card.
actions!(
    plugin_settings,
    [
        AddRecord,
        RemoveRecord,
        MoveRecordUp,
        MoveRecordDown,
        ToggleRecord,
    ]
);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [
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
        with_open_page(cx, |page, _, cx| page.move_record_action(-1, cx))
    });
    cx.on_action(|_: &MoveRecordDown, cx| {
        with_open_page(cx, |page, _, cx| page.move_record_action(1, cx))
    });
    cx.on_action(|_: &ToggleRecord, cx| {
        with_open_page(cx, |page, _, cx| page.toggle_record_action(cx))
    });
}
