//! Painting the bands between the sides and the unified gutter.

use std::rc::Rc;

use gpui::prelude::*;
use gpui::{Bounds, Entity, Hsla, PathBuilder, Pixels, TextRun, Window, canvas, font, point, px};

use crate::base::theme::{self, UiColors};
use crate::editor::Editor;
use crate::editor::model::diff::{Unified, UnifiedLine};
use crate::editor::ui::diff::BandGeometry;

/// A band from a block on the left to its block on the right: S-curves along the top and the
/// bottom, as the connectors of JetBrains' diff.
pub(in crate::editor::ui::diff) fn paint_band(
    bounds: Bounds<Pixels>,
    band: &BandGeometry,
    color: Hsla,
    window: &mut Window,
) {
    let x0 = bounds.left();
    let x1 = bounds.right();
    let xm = (x0 + x1) / 2.;
    let y = |offset: f32| bounds.top() + px(offset);
    let (lt, lb, rt, rb) = (
        y(band.left_top),
        y(band.left_bottom),
        y(band.right_top),
        y(band.right_bottom),
    );
    // An empty side still gets a sliver, so the band shows where the lines went.
    let (lb, rb) = (lb.max(lt + px(1.)), rb.max(rt + px(1.)));
    let mut path = PathBuilder::fill();
    path.move_to(point(x0, lt));
    path.curve_to(point(xm, (lt + rt) / 2.), point(xm, lt));
    path.curve_to(point(x1, rt), point(xm, rt));
    path.line_to(point(x1, rb));
    path.curve_to(point(xm, (lb + rb) / 2.), point(xm, rb));
    path.curve_to(point(x0, lb), point(xm, lb));
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// The unified view's gutter: the HEAD and the working copy line numbers, and a − or + mark,
/// following the editor's scroll.
pub(in crate::editor::ui::diff) fn unified_gutter(
    editor: Entity<Editor>,
    unified: Rc<Unified>,
    digits: usize,
    ui: UiColors,
) -> impl IntoElement {
    let column = digits as f32 * 8.6 + 10.;
    let width = column * 2. + 14.;
    canvas(
        |_, _, _| (),
        move |bounds, (), window, cx| {
            let scroll = editor.read(cx).scroll.y;
            let lh = theme::LINE_HEIGHT;
            let font_size = px(theme::FONT_SIZE - 1.);
            let first = (scroll / lh).floor().max(0.) as usize;
            let visible = (f32::from(bounds.size.height) / lh).ceil() as usize + 1;
            let text_system = window.text_system().clone();
            let run = |len: usize, color: Hsla| TextRun {
                len,
                font: font(theme::code_font()),
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                for (index, line) in unified.lines.iter().enumerate().skip(first).take(visible) {
                    let top = bounds.top() + px(index as f32 * lh - scroll);
                    let (old, new, mark, color) = match line {
                        UnifiedLine::Context { old, new } => (Some(*old), Some(*new), "", ui.dim),
                        UnifiedLine::Removed { old, .. } => {
                            (Some(*old), None, "−", ui.diff_deleted)
                        }
                        UnifiedLine::Added { new, .. } => (None, Some(*new), "+", ui.diff_added),
                    };
                    let mut paint_text = |text: String, right: f32, color: Hsla| {
                        let shaped = text_system.shape_line(
                            text.clone().into(),
                            font_size,
                            &[run(text.len(), color)],
                            None,
                        );
                        let x = bounds.left() + px(right) - shaped.width;
                        shaped.paint(point(x, top), px(lh), window, cx).ok();
                    };
                    if let Some(old) = old {
                        paint_text((old + 1).to_string(), column - 4., ui.dim);
                    }
                    if let Some(new) = new {
                        paint_text((new + 1).to_string(), column * 2. - 4., ui.dim);
                    }
                    if !mark.is_empty() {
                        paint_text(mark.to_string(), width - 3., color);
                    }
                }
            });
        },
    )
    .flex_none()
    .w(px(width))
    .h_full()
}
