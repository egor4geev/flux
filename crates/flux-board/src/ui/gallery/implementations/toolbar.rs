//! Top toolbar of the gallery: filter chips, sort dropdown, count, reset, search box,
//! Wall/List mode toggle, and interactive card-size slider.

use std::cell::Cell;
use std::rc::Rc;

use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::motion;
use flux_base::theme::{Theme, UiColors};
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, ClickEvent, Context, Div, Focusable, FontWeight, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Stateful, canvas, div, point, px,
    relative,
};

use crate::api::gallery::{GallerySort, GalleryViewMode};
use crate::model::enums::gallery_project_filter::GalleryProjectFilter;
use crate::model::implementations::gallery_dates::{board_count_label, when_filter_label};
use crate::model::implementations::gallery_layout::{MAX_ROW_HEIGHT, MIN_ROW_HEIGHT};
use crate::ui::gallery::enums::gallery_menu_kind::GalleryMenuKind;
use crate::ui::gallery::implementations::keys::{ClearSearch, LeaveSearch};
use crate::ui::gallery::structs::board_gallery::BoardGallery;

const CHIP_HEIGHT: f32 = 28.;
const SLIDER_TRACK_W: f32 = 76.;
const SLIDER_TRACK_COMPACT_W: f32 = 52.;
const SLIDER_THUMB: f32 = 13.;

impl BoardGallery {
    /// Renders the gallery header bar (`.ghead` in the prototype).
    pub(in crate::ui::gallery) fn render_toolbar(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let width = self.wall_width.get();
        let compact = width <= 1040.;
        let narrow = width <= 760.;
        let count_text = board_count_label(self.filtered.len());
        let has_filters = self.filters.has_active_filters();

        div()
            .flex_none()
            .w_full()
            .min_w_0()
            .px(px(if compact { 12. } else { 16. }))
            .py(px(if compact { 8. } else { 9. }))
            .border_b_1()
            .border_color(ui.divider)
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(if compact { 6. } else { 8. }))
            .child(self.render_filter_cluster(count_text, has_filters, compact, ui, cx))
            .child(self.render_tools_cluster(compact, narrow, ui, cx))
    }

    fn render_filter_cluster(
        &self,
        count_text: String,
        has_filters: bool,
        compact: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let project_val = match &self.filters.project {
            GalleryProjectFilter::All => None,
            GalleryProjectFilter::Shared => Some(tr("Shared").to_string()),
            GalleryProjectFilter::Project { name, .. } => Some(name.clone()),
        };
        let cat_val = self.filters.category.map(|c| c.label().to_string());
        let when_val = self.filters.when.map(|w| when_filter_label(w).to_string());
        let agent_val = self.filters.agent_id.as_deref().map(|id| {
            self.boards
                .iter()
                .find(|b| b.agent_id.as_deref() == Some(id))
                .and_then(|b| b.resolved_agent_name())
                .unwrap_or(id)
                .to_string()
        });

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(if compact { 4. } else { 5. }))
            .child(self.filter_chip(
                GalleryMenuKind::Project,
                tr("Project"),
                project_val,
                compact,
                ui,
                cx,
            ))
            .child(self.filter_chip(
                GalleryMenuKind::Category,
                tr("Kind"),
                cat_val,
                compact,
                ui,
                cx,
            ))
            .child(self.filter_chip(GalleryMenuKind::When, tr("When"), when_val, compact, ui, cx))
            .child(self.filter_chip(
                GalleryMenuKind::Agent,
                tr("Agent"),
                agent_val,
                compact,
                ui,
                cx,
            ))
            .child(self.sort_chip(compact, ui, cx))
            .child(
                div()
                    .px(px(3.))
                    .text_size(px(12.))
                    .text_color(ui.text_muted)
                    .whitespace_nowrap()
                    .child(count_text),
            )
            .when(has_filters, |row| {
                row.child(
                    div()
                        .id("gallery-reset-filters")
                        .h(px(26.))
                        .px(px(7.))
                        .rounded(px(7.))
                        .flex()
                        .items_center()
                        .text_size(px(12.))
                        .text_color(ui.accent_text)
                        .cursor_pointer()
                        .hover(move |s| s.bg(ui.accent_soft))
                        .active(motion::press)
                        .child(tr("Reset"))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.clear_filters_and_focus(window, cx);
                        })),
                )
            })
    }

    fn filter_chip(
        &self,
        kind: GalleryMenuKind,
        label: &'static str,
        value: Option<String>,
        compact: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let active = value.is_some();
        let text = value.unwrap_or_else(|| label.to_string());
        let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let measured = bounds.clone();
        let pad_l = if compact { 7. } else { 9. };
        let pad_r = if active {
            4.
        } else if compact {
            6.
        } else {
            8.
        };

        div()
            .id(("gallery-filter-chip", kind as usize))
            .relative()
            .flex_none()
            .h(px(CHIP_HEIGHT))
            .pl(px(pad_l))
            .pr(px(pad_r))
            .rounded(px(RADIUS_SM))
            .flex()
            .items_center()
            .gap(px(if compact { 4. } else { 5. }))
            .text_size(px(if compact { 12. } else { 12.5 }))
            .whitespace_nowrap()
            .cursor_pointer()
            .map(|chip| {
                if active {
                    chip.bg(ui.accent_soft)
                        .text_color(ui.accent_text)
                        .font_weight(FontWeight::MEDIUM)
                } else {
                    chip.bg(ui.hover)
                        .text_color(ui.text_soft)
                        .hover(move |s| s.bg(ui.pressed).text_color(ui.foreground))
                }
            })
            .child(
                canvas(move |at, _, _| measured.set(at), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(div().max_w(px(140.)).truncate().child(text))
            .child(filter_chip_tail(kind, active, ui, cx))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    let at = bounds.get();
                    this.toggle_menu(
                        kind,
                        point(at.left(), at.bottom() + px(4.)),
                        false,
                        window,
                        cx,
                    );
                }),
            )
    }

    fn sort_chip(&self, compact: bool, ui: UiColors, cx: &mut Context<Self>) -> Stateful<Div> {
        let label = match self.filters.sort {
            GallerySort::Newest => tr("Newest first"),
            GallerySort::LeastRecentlyOpened => tr("Least recently opened"),
            GallerySort::Title => tr("By title"),
        };
        let active = self.filters.sort != GallerySort::Newest;
        let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let measured = bounds.clone();
        let icon_color = if active { ui.accent_text } else { ui.dim };

        div()
            .id("gallery-sort-chip")
            .relative()
            .flex_none()
            .ml(px(if compact { 1. } else { 3. }))
            .h(px(CHIP_HEIGHT))
            .px(px(if compact { 7. } else { 9. }))
            .rounded(px(RADIUS_SM))
            .flex()
            .items_center()
            .gap(px(if compact { 4. } else { 5. }))
            .text_size(px(if compact { 12. } else { 12.5 }))
            .whitespace_nowrap()
            .cursor_pointer()
            .tooltip(ui::tooltip(tr("Sort order"), None))
            .map(|chip| {
                if active {
                    chip.bg(ui.accent_soft)
                        .text_color(ui.accent_text)
                        .font_weight(FontWeight::MEDIUM)
                } else {
                    chip.border_1()
                        .border_color(ui.divider)
                        .text_color(ui.text_muted)
                        .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
                }
            })
            .child(
                canvas(move |at, _, _| measured.set(at), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(icon(IconName::Swap, icon_color).size(px(12.)))
            .child(label)
            .child(icon(IconName::ChevronDown, icon_color).size(px(12.)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    let at = bounds.get();
                    this.toggle_menu(
                        GalleryMenuKind::Sort,
                        point(at.left(), at.bottom() + px(4.)),
                        false,
                        window,
                        cx,
                    );
                }),
            )
    }

    fn render_tools_cluster(
        &self,
        compact: bool,
        narrow: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let weak = cx.weak_entity();
        let mode_index = match self.mode {
            GalleryViewMode::Wall => 0,
            GalleryViewMode::List => 1,
        };
        let parts: [AnyElement; 2] = [
            mode_icon_part(
                "gallery-mode-wall",
                IconName::Gallery,
                tr("Wall"),
                mode_index == 0,
                ui,
            ),
            mode_icon_part(
                "gallery-mode-list",
                IconName::Menu,
                tr("List"),
                mode_index == 1,
                ui,
            ),
        ];
        let mode_switch = self.mode_segments.control(
            "gallery-view-mode",
            mode_index,
            25.,
            parts,
            move |idx, _, cx| {
                let next = if idx == 0 {
                    GalleryViewMode::Wall
                } else {
                    GalleryViewMode::List
                };
                weak.update(cx, |this, cx| this.set_view_mode(next, cx))
                    .ok();
            },
            ui,
        );

        div()
            .flex()
            .items_center()
            .gap(px(if compact { 6. } else { 8. }))
            .ml_auto()
            .when(narrow, |row| row.w_full())
            .child(self.render_search_box(compact, ui, cx))
            .child(mode_switch)
            .when(self.mode == GalleryViewMode::Wall, |row| {
                row.child(self.render_size_slider(compact, ui, cx))
            })
    }

    fn render_search_box(&self, compact: bool, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let has_query = !self.filters.query.is_empty();
        let search_w = if compact { 156. } else { 220. };
        div()
            .key_context("BoardGallerySearch")
            .relative()
            .flex_1()
            .min_w(px(116.))
            .w(px(search_w))
            .on_action(cx.listener(|this, _: &LeaveSearch, window, cx| {
                this.leave_search(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ClearSearch, window, cx| {
                this.clear_or_leave_search(window, cx);
            }))
            .child(self.search.clone())
            .when(has_query, |wrap| {
                wrap.child(
                    div()
                        .id("gallery-search-clear")
                        .absolute()
                        .right(px(6.))
                        .top(px(5.))
                        .size(px(20.))
                        .rounded(px(5.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(move |s| s.bg(ui.pressed))
                        .tooltip(ui::tooltip(tr("Clear search"), None))
                        .child(icon(IconName::Close, ui.text_muted).size(px(11.)))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.search.update(cx, |input, cx| input.set_text("", cx));
                            this.filters.query.clear();
                            this.rebuild(cx);
                            window.focus(&this.search.focus_handle(cx));
                        })),
                )
            })
    }

    fn render_size_slider(
        &self,
        compact: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let track_w = if compact {
            SLIDER_TRACK_COMPACT_W
        } else {
            SLIDER_TRACK_W
        };
        let fraction =
            ((self.row_height - MIN_ROW_HEIGHT) / (MAX_ROW_HEIGHT - MIN_ROW_HEIGHT)).clamp(0., 1.);
        let track_bounds = self.slider_bounds.clone();
        let thumb_left = (fraction * (track_w - SLIDER_THUMB)).round();

        div()
            .id("gallery-zoom-slider")
            .flex_none()
            .flex()
            .items_center()
            .gap(px(if compact { 5. } else { 7. }))
            .tooltip(ui::tooltip(tr("Card size"), Some("⌘+scroll".into())))
            .child(small_grid_glyph(ui.text_muted))
            .child(
                div()
                    .id("gallery-zoom-track")
                    .relative()
                    .w(px(track_w))
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .child(
                        canvas(
                            move |bounds, _, _| track_bounds.set(bounds),
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(3.))
                            .rounded(px(2.))
                            .bg(ui.pressed)
                            .overflow_hidden()
                            .child(div().h_full().w(relative(fraction)).bg(ui.accent)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(thumb_left))
                            .top(px((22. - SLIDER_THUMB) / 2.))
                            .size(px(SLIDER_THUMB))
                            .rounded(px(SLIDER_THUMB / 2.))
                            .bg(ui.elevated)
                            .border_1()
                            .border_color(ui.elevated_border)
                            .shadow(ui::island_shadow(ui)),
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.slider_dragging = true;
                            this.apply_slider_x(event.position.x, cx);
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                        if this.slider_dragging && event.pressed_button == Some(MouseButton::Left) {
                            this.apply_slider_x(event.position.x, cx);
                        } else if this.slider_dragging {
                            this.slider_dragging = false;
                        }
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseUpEvent, _, _| {
                            this.slider_dragging = false;
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseUpEvent, _, _| {
                            this.slider_dragging = false;
                        }),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(11.))
                    .h(px(9.))
                    .rounded(px(2.))
                    .border_1()
                    .border_color(UiColors::tint(ui.text_muted, 0.7)),
            )
    }

    fn apply_slider_x(&mut self, pointer_x: Pixels, cx: &mut Context<Self>) {
        let bounds = self.slider_bounds.get();
        let width = f32::from(bounds.size.width).max(1.);
        let share = ((f32::from(pointer_x - bounds.origin.x)) / width).clamp(0., 1.);
        let next = MIN_ROW_HEIGHT + share * (MAX_ROW_HEIGHT - MIN_ROW_HEIGHT);
        self.set_card_height(next, cx);
    }
}

fn filter_chip_tail(
    kind: GalleryMenuKind,
    active: bool,
    ui: UiColors,
    cx: &mut Context<BoardGallery>,
) -> AnyElement {
    if active {
        div()
            .id(("gallery-filter-clear", kind as usize))
            .size(px(18.))
            .rounded(px(5.))
            .flex()
            .items_center()
            .justify_center()
            .hover(move |s| s.bg(UiColors::tint(ui.accent, 0.18)))
            .child(icon(IconName::Close, ui.accent_text).size(px(11.)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.clear_single_filter(kind, cx);
            }))
            .into_any_element()
    } else {
        icon(IconName::ChevronDown, ui.dim)
            .size(px(12.))
            .into_any_element()
    }
}

fn mode_icon_part(
    id: &'static str,
    glyph: IconName,
    label: &'static str,
    chosen: bool,
    ui: UiColors,
) -> AnyElement {
    let color = if chosen { ui.foreground } else { ui.text_muted };
    div()
        .id(id)
        .w(px(27.))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .tooltip(ui::tooltip(label, None))
        .child(icon(glyph, color).size(px(14.)))
        .into_any_element()
}

/// 3×2 mini-grid icon on the left side of the card-size slider (matches `.gdots` in `gallery.css`).
fn small_grid_glyph(color: gpui::Hsla) -> Div {
    let dot = || {
        div()
            .size(px(3.))
            .rounded(px(1.))
            .bg(UiColors::tint(color, 0.7))
    };
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .flex()
                .gap(px(2.))
                .child(dot())
                .child(dot())
                .child(dot()),
        )
        .child(
            div()
                .flex()
                .gap(px(2.))
                .child(dot())
                .child(dot())
                .child(dot()),
        )
}
