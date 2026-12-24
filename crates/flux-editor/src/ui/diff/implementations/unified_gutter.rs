use gpui::prelude::*;
use gpui::{
    App, Bounds, ContentMask, FontWeight, Hsla, Pixels, TextRun, Window, canvas, fill, font, point,
    px, size,
};

use crate::model::diff::UnifiedLine;
use crate::ui::diff::UnifiedGutter;
use flux_base::theme::{self, UiColors};

/// A column of numbers: this wide, or as wide as the longest number with the space around it.
const COLUMN: f32 = 38.;

/// From a number to the end of its column.
const INSET: f32 = 9.;

/// The − and + of a changed line.
const SIGN: f32 = 16.;

impl UnifiedGutter {
    /// The width of a column in a text of `lines` lines.
    pub(in crate::ui::diff) fn column(lines: u32) -> f32 {
        let digits = lines.to_string().len() as f32;
        COLUMN.max(digits * theme::font_size() * 0.62 + INSET + 4.)
    }

    /// Follows the text's scroll: it is painted after the text, by the rows of this frame.
    pub(in crate::ui::diff) fn render(self) -> impl IntoElement {
        let width = self.column * 2. + SIGN;
        canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                window.with_content_mask(Some(ContentMask { bounds }), |window| {
                    self.paint(bounds, window, cx)
                });
            },
        )
        .flex_none()
        .w(px(width))
        .h_full()
    }

    fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let editor = self.editor.read(cx);
        let Some(layout) = editor.layout.clone() else {
            return;
        };
        let lh = layout.line_height;
        let row = |top: Pixels, rows: usize| {
            let size = size(bounds.size.width, lh * rows as f32);
            Bounds::new(point(bounds.left(), top), size)
        };
        // The bars of the folds.
        let visible = (bounds.size.height / lh).ceil() as usize + 1;
        let shown = layout.first_row..layout.first_row + visible;
        for (gap, first) in editor.wrap.gaps().in_rows(shown) {
            if let Some(color) = gap.fill {
                window.paint_quad(fill(row(layout.row_top(first), gap.rows), color));
            }
        }
        for index in layout.shown_lines() {
            if let Some(line) = self.unified.lines.get(index) {
                let area = row(layout.line_top(index), 1);
                self.paint_line(line, area, window, cx);
            }
        }
    }

    fn paint_line(
        &self,
        line: &UnifiedLine,
        area: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let ui = &self.ui;
        let (numbers, look) = match *line {
            UnifiedLine::Context { old, new } => ([Some(old), Some(new)], None),
            UnifiedLine::Removed { old, hunk } => {
                let look = ("−", ui.diff_deleted, ui.diff_deleted_bg, hunk);
                ([Some(old), None], Some(look))
            }
            UnifiedLine::Added { new, hunk } => {
                let look = ("+", ui.diff_added, ui.diff_added_bg, hunk);
                ([None, Some(new)], Some(look))
            }
        };
        let is_current = look.is_some_and(|(.., hunk)| hunk == self.current);
        let color = if is_current { ui.accent_text } else { ui.dim };
        if let Some((sign, line, background, hunk)) = look {
            window.paint_quad(fill(area, background));
            let end = self.column * 2. + SIGN - 4.;
            self.paint_text(sign.to_string(), end, line, false, area, window, cx);
            if self.left_out.get(hunk) == Some(&true) {
                window.paint_quad(fill(area, UiColors::tint(ui.editor, 0.5)));
            }
        }
        for (index, number) in numbers.into_iter().enumerate() {
            if let Some(number) = number {
                let end = self.column * (index + 1) as f32 - INSET;
                let number = (number + 1).to_string();
                self.paint_text(number, end, color, is_current, area, window, cx);
            }
        }
    }

    /// `text` ends `end` pixels from the left of `area`.
    #[allow(clippy::too_many_arguments)]
    fn paint_text(
        &self,
        text: String,
        end: f32,
        color: Hsla,
        strong: bool,
        area: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let mut font = font(theme::code_font());
        if strong {
            font.weight = FontWeight::SEMIBOLD;
        }
        let run = TextRun {
            len: text.len(),
            font,
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let system = window.text_system().clone();
        let shaped = system.shape_line(text.into(), px(theme::font_size()), &[run], None);
        let origin = point(area.left() + px(end) - shaped.width, area.top());
        shaped.paint(origin, area.size.height, window, cx).ok();
    }
}
