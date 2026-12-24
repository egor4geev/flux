use gpui::prelude::*;
use gpui::{Div, div};

/// The place of everything the chat draws, top to bottom: over the whole chat, out of the layout
/// around it.
///
/// The boxes around a chat all fill their places, yet the layout asks each of them for its size
/// first, and a block that is only asked lays out what is in it at a draft width. When the final
/// size of such a box then comes from what the layout remembers, the draft stays on the screen: a
/// long message in the queue stretched the field past the window (0.10.0-beta.2). Out of the
/// layout, the chat is laid out once, in the place it has.
pub(in crate::ui::chat) fn frame() -> Div {
    div().absolute().inset_0().flex().flex_col()
}

#[cfg(test)]
mod tests {
    use gpui::{Length, Position, Styled, px};

    use super::frame;

    #[test]
    fn the_layout_around_the_chat_does_not_measure_its_content() {
        let mut frame = frame();
        let style = frame.style();
        assert!(matches!(style.position, Some(Position::Absolute)));
        let inset = &style.inset;
        for side in [&inset.top, &inset.right, &inset.bottom, &inset.left] {
            assert_eq!(*side, Some(Length::from(px(0.))));
        }
    }
}
