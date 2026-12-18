//! A note of the dialog and a commit's age.

use std::time::{SystemTime, UNIX_EPOCH};

use gpui::prelude::*;
use gpui::{SharedString, div, px};

use crate::base::theme;
use crate::i18n::{tr, trf};

/// A quiet line of text in place of a list.
pub(crate) fn note(text: impl Into<SharedString>, ui: crate::base::theme::UiColors) -> gpui::Div {
    div()
        .px_3()
        .py_1p5()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.dim)
        .child(text.into())
}

pub(crate) fn now_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

/// How long ago, shortly: "just now", "5 min", "3 h", "2 d".
pub(crate) fn age(now: i64, time: i64) -> String {
    let seconds = (now - time).max(0);
    match seconds {
        0..60 => tr("just now").to_string(),
        60..3600 => trf("{0} min", &[&(seconds / 60)]),
        3600..86_400 => trf("{0} h", &[&(seconds / 3600)]),
        _ => trf("{0} d", &[&(seconds / 86_400)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages_are_short() {
        assert_eq!(age(100, 90), "just now");
        assert_eq!(age(10_000, 10_000 - 300), "5 min");
        assert_eq!(age(100_000, 100_000 - 7200), "2 h");
        assert_eq!(age(1_000_000, 1_000_000 - 3 * 86_400), "3 d");
    }
}
