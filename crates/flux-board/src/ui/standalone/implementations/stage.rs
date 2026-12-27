//! Opaque full-screen board stage (snapshot fallback + host page bounds reporting + phone frame)
//! and the "Ask Agent" dropdown menu.

use flux_base::components::{self as ui, RADIUS_POPUP};
use flux_base::icons::icon;
use flux_base::motion::Appear;
use flux_base::popup;
use flux_base::theme::{Theme, UiColors};
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, ClickEvent, Context, Corner, Corners, Div, MouseButton, MouseDownEvent,
    ObjectFit, Pixels, Window, anchored, canvas, deferred, div, fill, img, point, px, size,
};

use crate::api::gallery::SavedBoardSummary;
use crate::model::implementations::standalone_session::fit_phone_frame;
use crate::ui::standalone::structs::standalone_board::StandaloneBoard;

const MENU_MIN_WIDTH: f32 = 196.;
const MENU_PADDING: f32 = 6.;
const ITEM_HEIGHT: f32 = 28.;
const DOT_GRID_STEP: f32 = 22.;
const BOUNDS_DIFF_EPSILON: f32 = 0.5;

impl StandaloneBoard {
    /// Renders the full-bleed opaque stage below the top bar, measuring exact logical coordinates
    /// for the host native web page and rendering the lazy snapshot until `page_ready` is true.
    pub(in crate::ui::standalone) fn render_stage(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let Some(board) = self.session.current() else {
            return div().flex_1().min_h_0().bg(ui.editor);
        };
        let phone = self.session.is_phone_layout();
        let bg = if board.is_site && !phone {
            gpui::white()
        } else {
            ui.editor
        };

        if phone {
            return self.render_phone_stage(board, ui, cx);
        }

        let viewport_bounds = self.viewport_bounds.clone();
        let page_bounds = self.page_bounds.clone();
        let weak = cx.weak_entity();

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .bg(bg)
            .overflow_hidden()
            .child(
                canvas(
                    move |bounds, _, cx| {
                        viewport_bounds.set(bounds);
                        if bounds_changed(page_bounds.get(), bounds) {
                            page_bounds.set(bounds);
                            let weak = weak.clone();
                            cx.defer(move |cx| {
                                weak.update(cx, |this, cx| this.report_stage_bounds(cx))
                                    .ok();
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .when(self.session.page_ready(), |surface| {
                surface.child(native_surface(0.))
            })
            .when(!self.session.page_ready(), |stage| {
                stage.child(self.render_stage_placeholder(board, ui))
            })
    }

    fn render_phone_stage(
        &self,
        board: &SavedBoardSummary,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let outer = self.viewport_bounds.get();
        let stage_w = f32::from(outer.size.width).max(360.);
        let stage_h = f32::from(outer.size.height).max(400.);
        let (pw, ph) = fit_phone_frame(board.aspect_size.unwrap_or((390, 760)), stage_w, stage_h);
        let dots = UiColors::tint(ui.foreground, 0.08);
        let viewport_bounds = self.viewport_bounds.clone();
        let page_bounds = self.page_bounds.clone();
        let weak_outer = cx.weak_entity();
        let weak_frame = cx.weak_entity();

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .bg(ui.editor)
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .child(
                canvas(
                    move |bounds, _, cx| {
                        if bounds_changed(viewport_bounds.get(), bounds) {
                            viewport_bounds.set(bounds);
                            let weak = weak_outer.clone();
                            cx.defer(move |cx| {
                                weak.update(cx, |_, cx| cx.notify()).ok();
                            });
                        }
                    },
                    move |bounds, _, window, _| paint_dot_grid(bounds, dots, window),
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .relative()
                    .w(px(pw))
                    .h(px(ph))
                    .rounded(px(26.))
                    .overflow_hidden()
                    .bg(if board.is_site {
                        gpui::white()
                    } else {
                        ui.island
                    })
                    .border_1()
                    .border_color(ui.island_border)
                    .shadow(ui::popover_shadow(ui))
                    .child(
                        canvas(
                            move |bounds, _, cx| {
                                if bounds_changed(page_bounds.get(), bounds) {
                                    page_bounds.set(bounds);
                                    let weak = weak_frame.clone();
                                    cx.defer(move |cx| {
                                        weak.update(cx, |this, cx| this.report_stage_bounds(cx))
                                            .ok();
                                    });
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .when(self.session.page_ready(), |surface| {
                        surface.child(native_surface(26.))
                    })
                    .when(!self.session.page_ready(), |frame| {
                        frame.child(self.render_stage_placeholder(board, ui))
                    }),
            )
    }

    fn render_stage_placeholder(&self, board: &SavedBoardSummary, ui: UiColors) -> AnyElement {
        match &self.snapshot {
            Some(image) => img(image.clone())
                .size_full()
                .object_fit(ObjectFit::Contain)
                .into_any_element(),
            None => div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .text_color(ui.text_muted)
                .child(icon(board.category.icon(), ui.dim).size(px(36.)))
                .child(div().text_size(px(13.)).child(board.title.clone()))
                .into_any_element(),
        }
    }

    /// Renders the "Ask Agent" dropdown menu anchored below the top bar button.
    pub(in crate::ui::standalone) fn render_ask_menu(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (position, selected) = self.ask_menu?;
        let ui = Theme::ui(cx);
        // A windowed WebView2 child receives pointer events ahead of a GPUI popup.
        // On Windows keep the same choices inside the existing toolbar, never over the page.
        let inline = cfg!(windows);
        let options = self.ask_menu_options();
        let rows: Vec<AnyElement> = options
            .into_iter()
            .enumerate()
            .map(|(idx, (glyph, label, target))| {
                let on = idx == selected;
                div()
                    .id(("standalone-ask-opt", idx))
                    .when(!inline, |item| item.flex_none())
                    .when(inline, |item| {
                        item.min_w_0().overflow_hidden().whitespace_nowrap()
                    })
                    .h(px(ITEM_HEIGHT))
                    .px_2p5()
                    .rounded(px(RADIUS_POPUP - MENU_PADDING))
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_size(px(13.))
                    .text_color(if on { ui.foreground } else { ui.text_soft })
                    .cursor_pointer()
                    .when(on, |row| row.bg(ui.pressed))
                    .when(!on, |row| {
                        row.hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
                    })
                    .child(icon(glyph, ui.text_muted).size(px(14.)))
                    .child(label)
                    .when(inline, |row| row.tooltip(ui::tooltip(label, None)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.run_ask_target(target, cx);
                    }))
                    .into_any_element()
            })
            .collect();

        if inline {
            let close = div()
                .id("standalone-ask-cancel")
                .size(px(28.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .rounded(px(7.))
                .hover(move |style| style.bg(ui.hover))
                .tooltip(ui::tooltip(flux_base::i18n::tr("Cancel"), None))
                .child(icon(flux_base::icons::IconName::Close, ui.text_muted).size(px(14.)))
                .on_click(cx.listener(|this, _, _, cx| this.close_ask_menu(cx)));
            return Some(
                div()
                    .id("standalone-ask-inline")
                    .size_full()
                    .px_2()
                    .flex()
                    .justify_end()
                    .items_center()
                    .gap_1()
                    .children(rows)
                    .child(close)
                    .into_any_element(),
            );
        }

        let panel = popup::panel(ui)
            .id("standalone-ask-menu")
            .occlude()
            .min_w(px(MENU_MIN_WIDTH))
            .p(px(MENU_PADDING))
            .flex()
            .flex_col()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(|this, _: &MouseDownEvent, _, cx| {
                this.close_ask_menu(cx);
            }))
            .children(rows);

        let place = anchored()
            .position(position)
            .anchor(Corner::TopRight)
            .snap_to_window_with_margin(px(popup::WINDOW_MARGIN))
            .child(Appear::pop((1., 0.)).apply("standalone-ask-pop", panel));
        Some(deferred(place).with_priority(2).into_any_element())
    }
}

fn bounds_changed(prev: Bounds<Pixels>, next: Bounds<Pixels>) -> bool {
    (f32::from(prev.origin.x) - f32::from(next.origin.x)).abs() >= BOUNDS_DIFF_EPSILON
        || (f32::from(prev.origin.y) - f32::from(next.origin.y)).abs() >= BOUNDS_DIFF_EPSILON
        || (f32::from(prev.size.width) - f32::from(next.size.width)).abs() >= BOUNDS_DIFF_EPSILON
        || (f32::from(prev.size.height) - f32::from(next.size.height)).abs() >= BOUNDS_DIFF_EPSILON
}

fn paint_dot_grid(bounds: Bounds<Pixels>, color: gpui::Hsla, window: &mut Window) {
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    if width <= 1. || height <= 1. {
        return;
    }
    let dot = size(px(2.), px(2.));
    let mut y = 11.0f32;
    while y < height {
        let mut x = 11.0f32;
        while x < width {
            let at = bounds.origin + point(px(x), px(y));
            window.paint_quad(fill(Bounds::new(at, dot), color).corner_radii(Corners::all(px(1.))));
            x += DOT_GRID_STEP;
        }
        y += DOT_GRID_STEP;
    }
}

/// Cut through every layer only after the platform has placed and enabled the page.
fn native_surface(radius: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| window.paint_native_surface(bounds, px(radius)),
    )
    .absolute()
    .inset_0()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_changed_detects_first_layout_and_resize_steps() {
        let zero = Bounds::default();
        let first = Bounds::new(point(px(0.), px(44.)), size(px(1200.), px(756.)));
        assert!(bounds_changed(zero, first));
        assert!(!bounds_changed(first, first));

        let tiny = Bounds::new(point(px(0.), px(44.)), size(px(1200.2), px(756.)));
        assert!(!bounds_changed(first, tiny));

        let resized = Bounds::new(point(px(0.), px(44.)), size(px(980.), px(640.)));
        assert!(bounds_changed(first, resized));
    }

    #[test]
    fn phone_frame_uses_outer_viewport_without_recursive_shrinking() {
        let outer_w = 1200.0;
        let outer_h = 756.0;
        let first = fit_phone_frame((390, 760), outer_w, outer_h);
        // Recomputing from outer viewport across repeated frames stays stable (never collapses to 187x364).
        let second = fit_phone_frame((390, 760), outer_w, outer_h);
        assert_eq!(first, second);
        assert!(first.0 >= 360. && first.1 >= 700., "got {first:?}");
    }
}
