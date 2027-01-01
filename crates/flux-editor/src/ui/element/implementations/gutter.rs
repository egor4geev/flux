//! The gutter's measures: the column of line numbers, with room for the bulb before them; what is
//! left of the editor's width for the text.

use flux_base::theme;
use gpui::{App, Pixels, Window, font, px};

use crate::Editor;
use crate::scrollbar::lane_width;
use crate::ui::breakpoints::slot_width;
use crate::ui::gutter_marks::column_width;
use crate::wrap::WrapParams;

/// The width of a character of the code font.
pub(in crate::ui) fn em(window: &Window) -> Pixels {
    let text_system = window.text_system();
    text_system
        .em_advance(
            text_system.resolve_font(&font(theme::code_font())),
            px(theme::font_size()),
        )
        .unwrap_or(px(8.))
}

/// The characters before the longest number, unless breakpoints have their place there.
const LEAD: usize = 2;

/// How many characters wide the gutter is: the longest number (three digits at least), two before
/// it and one after.
fn columns(lines: usize) -> usize {
    LEAD + digits(lines).max(3) + 1
}

fn digits(number: usize) -> usize {
    number.to_string().len()
}

/// The gutter's width without the annotations: the numbers, the breakpoints before them and the marks
/// after them. A message field has none.
pub(in crate::ui) fn width(editor: &Editor, em: Pixels) -> Pixels {
    match editor.message {
        Some(_) => px(0.),
        None => {
            let lines = editor.document.text().len_lines();
            numbers_width(lines, slot_width(editor), em) + column_width(editor)
        }
    }
}

/// The numbers with what is before them: the breakpoints' place, or characters left empty.
fn numbers_width(lines: usize, slot: Option<Pixels>, em: Pixels) -> Pixels {
    let columns = columns(lines);
    match slot {
        Some(slot) => slot + em * (columns - LEAD) as f32,
        None => em * columns as f32,
    }
}

/// How wide the text of `editor` is in a view `width` wide: past the numbers, before the scrollbar's
/// lane.
pub(in crate::ui) fn text_width(editor: &Editor, width: Pixels, em: Pixels) -> Pixels {
    width - self::width(editor, em) - lane_width(editor)
}

/// How the lines wrap in a text `width` wide. They end a character before its edge: room for the
/// caret and the wrap sign.
pub(in crate::ui) fn wrap_params(width: Pixels, em: Pixels, cx: &App) -> WrapParams {
    let settings = flux_base::settings::editor(cx);
    WrapParams {
        width: f32::from(width) - theme::TEXT_PADDING - f32::from(em) * 1.5,
        space: f32::from(em),
        keep_indent: settings.soft_wrap_indent,
        extra_indent: settings.soft_wrap_extra_indent,
    }
}

/// How far from the gutter's left edge the number of a line (counting from one) starts, without
/// the annotations.
pub(in crate::ui) fn number_left(editor: &Editor, number: usize, em: Pixels) -> Pixels {
    let columns = columns(editor.document.text().len_lines());
    let before = columns.saturating_sub(1 + digits(number));
    match slot_width(editor) {
        Some(slot) => slot + em * before.saturating_sub(LEAD) as f32,
        None => em * before as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_longest_number_leaves_two_characters_before_it() {
        for lines in [1, 38, 999, 1000, 123_456] {
            assert_eq!(columns(lines) - 1 - digits(lines).max(3), 2);
        }
    }

    #[test]
    fn breakpoints_have_their_place_instead_of_the_empty_characters() {
        let em = px(8.);
        // Without a debugger — as it was: two characters, the number, one more.
        assert_eq!(numbers_width(40, None, em), px(6. * 8.));
        assert_eq!(numbers_width(12_345, None, em), px(8. * 8.));
        assert_eq!(numbers_width(40, Some(px(26.)), em), px(26. + 4. * 8.));
        assert_eq!(numbers_width(12_345, Some(px(26.)), em), px(26. + 6. * 8.));
    }
}
