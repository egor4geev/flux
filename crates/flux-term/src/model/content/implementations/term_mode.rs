use alacritty_terminal::term::TermMode as AlacrittyMode;

use crate::model::content::{MouseMode, TermMode};

impl From<AlacrittyMode> for TermMode {
    fn from(mode: AlacrittyMode) -> Self {
        let mouse = if mode.contains(AlacrittyMode::MOUSE_MOTION) {
            MouseMode::Motion
        } else if mode.contains(AlacrittyMode::MOUSE_DRAG) {
            MouseMode::Drag
        } else if mode.contains(AlacrittyMode::MOUSE_REPORT_CLICK) {
            MouseMode::Click
        } else {
            MouseMode::None
        };
        Self {
            app_cursor: mode.contains(AlacrittyMode::APP_CURSOR),
            app_keypad: mode.contains(AlacrittyMode::APP_KEYPAD),
            alt_screen: mode.contains(AlacrittyMode::ALT_SCREEN),
            bracketed_paste: mode.contains(AlacrittyMode::BRACKETED_PASTE),
            focus_reporting: mode.contains(AlacrittyMode::FOCUS_IN_OUT),
            mouse,
            mouse_sgr: mode.contains(AlacrittyMode::SGR_MOUSE),
            mouse_utf8: mode.contains(AlacrittyMode::UTF8_MOUSE),
            alternate_scroll: mode.contains(AlacrittyMode::ALTERNATE_SCROLL),
            line_feed_new_line: mode.contains(AlacrittyMode::LINE_FEED_NEW_LINE),
        }
    }
}
