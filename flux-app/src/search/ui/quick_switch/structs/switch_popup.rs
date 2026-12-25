use gpui::{FocusHandle, Hsla, ScrollHandle, SharedString, Subscription};

use crate::base::icon_themes::IconThemeInfo;
use crate::base::theme::ThemeInfo;
use crate::search::ui::quick_switch::{Kept, Level};

pub struct QuickSwitch {
    pub(in crate::search::ui::quick_switch) focus_handle: FocusHandle,
    pub(in crate::search::ui::quick_switch) level: Level,
    pub(in crate::search::ui::quick_switch) selected: usize,
    /// The row of the first level a level was opened from: going back selects it again.
    pub(in crate::search::ui::quick_switch) root_selected: usize,
    pub(in crate::search::ui::quick_switch) scroll: ScrollHandle,
    /// The choices of the levels, read when the popup opens: the themes with their colors.
    pub(in crate::search::ui::quick_switch) themes: Vec<(ThemeInfo, Option<[Hsla; 3]>)>,
    pub(in crate::search::ui::quick_switch) icon_sets: Vec<IconThemeInfo>,
    /// The theme shown when the popup opened: the one checked while others are looked at.
    pub(in crate::search::ui::quick_switch) current_theme: SharedString,
    /// What was chosen before anything was looked at.
    pub(in crate::search::ui::quick_switch) kept: Kept,
    /// Closing the popup any way (Esc, a click outside) shows what is chosen again.
    pub(in crate::search::ui::quick_switch) _release: Subscription,
}
