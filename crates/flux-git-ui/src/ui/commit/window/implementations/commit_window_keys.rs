//! The keys of the window that work from both of its halves.

use gpui::{App, KeyBinding, actions};

use crate::ui::commit::panel::{CommitAndPush, CommitChanges};
use flux_editor::diff_view::{NextDifference, PreviousDifference};

actions!(commit_window, [Close]);

pub fn init(cx: &mut App) {
    let window = Some("CommitWindow");
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("escape", Close, window),
            KeyBinding::new("f7", NextDifference, window),
            KeyBinding::new("shift-f7", PreviousDifference, window),
            KeyBinding::new("cmd-enter", CommitChanges, window),
            KeyBinding::new("alt-shift-cmd-k", CommitAndPush, window),
        ],
    );
}
