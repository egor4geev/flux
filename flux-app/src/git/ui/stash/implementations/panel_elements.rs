//! Small elements of the panel: a node's chevron, a stash's age.

use std::time::{SystemTime, UNIX_EPOCH};

use gpui::prelude::*;
use gpui::{div, px};

use crate::base::icons;
use crate::base::theme::UiColors;
use crate::git::ui::stash::CHEVRON_WIDTH;
use crate::i18n::{tr, trf};

const CHEVRON_SIZE: f32 = 12.;

/// A node's chevron: right when closed, down when open, turning in between (`openness` 0 → 1,
/// [`Disclosure::chevron`]); for a file, an empty column.
///
/// [`Disclosure::chevron`]: crate::base::motion::Disclosure::chevron
pub(in crate::git::ui::stash) fn chevron(
    expandable: bool,
    openness: f32,
    ui: UiColors,
) -> impl IntoElement {
    div()
        .flex_none()
        .w(px(CHEVRON_WIDTH))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .children(expandable.then(|| icons::chevron(openness, ui.dim).size(px(CHEVRON_SIZE))))
}

pub(in crate::git::ui::stash) fn now_seconds() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

/// How long ago, shortly: "just now", "5 min", "3 h", "2 d".
pub(in crate::git::ui::stash) fn age(now: i64, time: i64) -> String {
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
