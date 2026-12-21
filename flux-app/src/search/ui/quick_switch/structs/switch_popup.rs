use gpui::{FocusHandle, SharedString, Subscription};

use crate::base::icon_themes::IconThemeInfo;
use crate::base::theme::ThemeInfo;
use crate::search::ui::quick_switch::Level;

pub struct QuickSwitch {
    pub(in crate::search::ui::quick_switch) focus_handle: FocusHandle,
    pub(in crate::search::ui::quick_switch) level: Level,
    pub(in crate::search::ui::quick_switch) selected: usize,
    /// The row of the first level a level was opened from: going back selects it again.
    pub(in crate::search::ui::quick_switch) root_selected: usize,
    /// The choices of the levels, read when the popup opens.
    pub(in crate::search::ui::quick_switch) themes: Vec<ThemeInfo>,
    pub(in crate::search::ui::quick_switch) icon_sets: Vec<IconThemeInfo>,
    /// The theme shown when the theme level opened: the one checked while others are looked at.
    pub(in crate::search::ui::quick_switch) current_theme: SharedString,
    /// Closing the popup any way (Esc, a click outside) shows the chosen theme again.
    pub(in crate::search::ui::quick_switch) _release: Subscription,
}
