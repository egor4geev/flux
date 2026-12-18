use gpui::{
    App, Bounds, ContentMask, Element, ElementId, ElementInputHandler, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, ShapedLine, Style, TextRun, UnderlineStyle,
    Window, fill, font, point, px, relative, size,
};

use crate::base::display::display_line;
use crate::base::theme::Theme;
use crate::base::ui::input::{InputElement, InputLayout, InputPrepaint};
use crate::editor::element::LineLayout;

const CURSOR_WIDTH: f32 = 2.;

/// What a masked field shows for each character.
const MASK: char = '•';

impl IntoElement for InputElement {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for InputElement {
    type RequestLayoutState = ();
    type PrepaintState = InputPrepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = self.input.read(cx).line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> InputPrepaint {
        let ui = Theme::ui(cx);
        let input = self.input.read(cx);
        let text = input.document.text().clone();
        let primary = input.document.selection().primary();
        let marked = input.marked_range.clone();
        let focused = input.focus_handle.is_focused(window);
        let placeholder_text = input.placeholder.clone();
        let masked = input.masked;
        let family = input.font_family();
        let font_size = input.text_size();
        let mut scroll_x = input.scroll_x;

        let run = |len: usize, color| TextRun {
            len,
            font: font(family),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let (display, char_to_byte) = if masked {
            masked_line(text.len_chars())
        } else {
            display_line(&text, 0)
        };
        // The IME composition is underlined.
        let runs = match &marked {
            Some(marked) if !display.is_empty() => {
                let start = char_to_byte[marked.start.min(char_to_byte.len() - 1)];
                let end = char_to_byte[marked.end.min(char_to_byte.len() - 1)];
                let mut underlined = run(end - start, ui.foreground);
                underlined.underline = Some(UnderlineStyle {
                    thickness: px(1.),
                    color: Some(ui.foreground),
                    wavy: false,
                });
                [
                    run(start, ui.foreground),
                    underlined,
                    run(display.len() - end, ui.foreground),
                ]
                .into_iter()
                .filter(|run| run.len > 0)
                .collect()
            }
            _ => vec![run(display.len(), ui.foreground)],
        };
        let text_system = window.text_system().clone();
        let shaped = text_system.shape_line(display.into(), font_size, &runs, None);
        let line = LineLayout {
            shaped,
            char_to_byte,
        };
        let placeholder = (text.len_chars() == 0 && !placeholder_text.is_empty()).then(|| {
            let runs = [run(placeholder_text.len(), ui.dim)];
            text_system.shape_line(placeholder_text, font_size, &runs, None)
        });

        // Offset: the cursor stays within the field, with no empty space on the right when the text
        // gets shorter.
        let width = bounds.size.width;
        let cursor_width = px(CURSOR_WIDTH);
        let cursor_x = line.x_for_column(primary.head);
        if cursor_x - scroll_x > width - cursor_width {
            scroll_x = cursor_x - width + cursor_width;
        }
        if cursor_x < scroll_x {
            scroll_x = cursor_x;
        }
        let max_scroll = (line.shaped.width + cursor_width - width).max(px(0.));
        scroll_x = scroll_x.clamp(px(0.), max_scroll);
        let origin = point(bounds.left() - scroll_x, bounds.top());

        let selection = (!primary.is_empty()).then(|| {
            fill(
                Bounds::from_corners(
                    point(origin.x + line.x_for_column(primary.from()), bounds.top()),
                    point(origin.x + line.x_for_column(primary.to()), bounds.bottom()),
                ),
                ui.selection,
            )
        });
        let cursor = focused.then(|| {
            fill(
                Bounds::new(
                    point(origin.x + cursor_x, bounds.top()),
                    size(cursor_width, bounds.size.height),
                ),
                ui.cursor,
            )
        });

        self.input.update(cx, |input, _| input.scroll_x = scroll_x);
        InputPrepaint {
            line,
            placeholder,
            origin,
            selection,
            cursor,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        state: &mut InputPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        let line_height = bounds.size.height;
        let origin = state.origin;
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if let Some(selection) = state.selection.take() {
                window.paint_quad(selection);
            }
            match &state.placeholder {
                Some(placeholder) => placeholder.paint(bounds.origin, line_height, window, cx),
                None => state.line.shaped.paint(origin, line_height, window, cx),
            }
            .ok();
            if let Some(cursor) = state.cursor.take() {
                window.paint_quad(cursor);
            }
        });

        let line = std::mem::replace(
            &mut state.line,
            LineLayout {
                shaped: ShapedLine::default(),
                char_to_byte: vec![0],
            },
        );
        self.input.update(cx, |input, _| {
            input.layout = Some(InputLayout {
                line,
                origin,
                bounds,
            })
        });
    }
}

/// The line of a masked field of `chars` characters: a dot each, and the byte offsets of the dots
/// (as [`display_line`] gives them).
fn masked_line(chars: usize) -> (String, Vec<usize>) {
    let display: String = std::iter::repeat_n(MASK, chars).collect();
    let char_to_byte = (0..=chars).map(|column| column * MASK.len_utf8()).collect();
    (display, char_to_byte)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_masked_line_is_a_dot_per_character() {
        assert_eq!(masked_line(0), (String::new(), vec![0]));
        assert_eq!(masked_line(3), ("•••".to_string(), vec![0, 3, 6, 9]));
    }
}
