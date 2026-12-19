//! A tab's parts: the dot, the close button's reveal, a shortened label.

use gpui::prelude::*;
use gpui::{Hsla, IntoElement, div, px};

use crate::base::motion::{self, TransitionExt};

/// The dot at a tab's right edge (unsaved changes, a terminal's bell): it pops in with a bounce and
/// shrinks away (as the launchpad's marker of an open window); under the pointer of the tab
/// (`group`), it fades out for the "×" ([`close_reveal`]).
pub fn dot(shown: bool, color: Hsla, group: &'static str) -> impl IntoElement {
    let (target, curve) = if shown {
        (1., motion::BOUNCE)
    } else {
        (0., motion::EXIT)
    };
    div()
        .id("dot")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .group_hover(group, |style| style.opacity(0.))
        .child(
            div()
                .size(px(7.))
                .rounded(px(4.))
                .bg(color)
                .with_transition("dot-grown", target, curve, |dot, grown| {
                    dot.opacity((grown * 3.).clamp(0., 1.))
                        .transform_scale(grown.max(0.))
                        .transform_origin(0.5, 0.5)
                }),
        )
}

/// A tab's "×" (filling its box at the tab's right edge): shown when `shown` — fading in and out as
/// that changes — and under the pointer of the tab (`group`), fading in (an id keeps the fade).
pub fn close_reveal(close: impl IntoElement, shown: bool, group: &'static str) -> impl IntoElement {
    div()
        .id("close-reveal")
        .absolute()
        .inset_0()
        .group_hover(group, |style| style.opacity(1.))
        .child(close)
        .with_transition(
            "close-shown",
            if shown { 1. } else { 0. },
            motion::FADE,
            |close, shown| close.opacity(shown),
        )
}

/// Shortens in the middle: "start…end", so that both the beginning of the name and the extension
/// stay visible. The font is monospaced, so the character count is also the width. (gpui's own
/// ellipsis does not work here: in a scrollable strip the text width is unconstrained.)
pub(crate) fn shorten(text: &str, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars {
        return text.to_string();
    }
    let head = (max_chars - 1) / 2;
    let tail = max_chars - 1 - head;
    let mut short: String = chars[..head].iter().collect();
    short.push('…');
    short.extend(&chars[chars.len() - tail..]);
    short
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_labels_are_shortened_in_the_middle() {
        assert_eq!(shorten("main.rs", 9), "main.rs");
        assert_eq!(shorten("abcdefghij.md", 9), "abcd…j.md");
        assert_eq!(shorten("абвгдеёжзий", 5), "аб…ий");
        assert_eq!(shorten("zsh", 8), "zsh");
        assert_eq!(shorten("very-long-process", 7), "ver…ess");
    }
}
