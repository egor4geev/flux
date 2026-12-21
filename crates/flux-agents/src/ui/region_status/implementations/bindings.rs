use gpui::{App, KeyBinding, actions};

use crate as claude;
use flux_base::region_guard::CheckCountry;

actions!(region_popover, [Dismiss]);

pub(in crate::ui::region_status) const CONTEXT: &str = "RegionPopover";

pub fn init(cx: &mut App) {
    let popover = Some(CONTEXT);
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("escape", Dismiss, popover),
            KeyBinding::new("enter", CheckCountry, popover),
            KeyBinding::new("cmd-,", claude::OpenSettings, popover),
        ],
    );
}
