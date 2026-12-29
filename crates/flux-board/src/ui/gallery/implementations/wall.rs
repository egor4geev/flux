//! Virtualized justified card wall (`gpui::list`) with dot-grid backdrop, lazy snapshots,
//! date-group headings, highlight snippets, wheel/pinch zoom, and keyboard focus rings.

use flux_base::api::Appearance;
use flux_base::components::RADIUS_MD;
use flux_base::icons::icon;
use flux_base::theme::{Theme, UiColors};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, BoxShadow, ClickEvent, Context, Corners, FontWeight, ObjectFit, PinchEvent,
    ReadGlobal, ScrollDelta, ScrollWheelEvent, Stateful, WeakEntity, Window, canvas, div, fill,
    img, list, point, px, size,
};

use crate::api::gallery::GalleryEvent;
use crate::model::enums::gallery_wall_row::GalleryWallRow;
use crate::model::implementations::gallery_dates::{data_freshness, format_date, show_data_row};
use crate::model::implementations::gallery_layout::wall_pad_x;
use crate::model::structs::gallery_packed_card::GalleryPackedCard;
use crate::ui::gallery::implementations::empty::{agent_mark, render_highlighted, render_snippet};
use crate::ui::gallery::implementations::snapshots::snapshot_for_fields;
use crate::ui::gallery::structs::board_gallery::BoardGallery;

const DOT_GRID_STEP: f32 = 24.;

impl BoardGallery {
    /// Renders the virtualized wall area: subtle dot grid behind `gpui::list` of packed rows.
    pub(in crate::ui::gallery) fn render_wall(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let ui = Theme::ui(cx);
        let weak = cx.weak_entity();
        let weak_resize = cx.weak_entity();
        let wall_width = self.wall_width.clone();
        let dots = UiColors::tint(ui.foreground, 0.08);
        let focused = self.focus_handle.is_focused(window);
        let dark_theme = Theme::global(cx).appearance == Appearance::Dark;

        let wall_list = list(self.wall_list.clone(), move |row_idx, _window, cx| {
            render_wall_row(&weak, row_idx, focused, dark_theme, cx)
        })
        .size_full();

        div()
            .id("gallery-wall-surface")
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .child(
                canvas(
                    move |bounds, _, cx| {
                        let w = f32::from(bounds.size.width);
                        if w > 1. && (w - wall_width.get()).abs() > 1. {
                            wall_width.set(w);
                            let weak = weak_resize.clone();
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
            .child(wall_list)
            .on_scroll_wheel(cx.listener(|this, event: &ScrollWheelEvent, _, cx| {
                if !event.modifiers.platform && !event.modifiers.control {
                    return;
                }
                cx.stop_propagation();
                let dy = match event.delta {
                    ScrollDelta::Lines(delta) => delta.y * 24.,
                    ScrollDelta::Pixels(delta) => f32::from(delta.y),
                };
                let factor = if event.modifiers.control { 2.0 } else { 0.8 };
                this.set_card_height(this.row_height + dy * factor, cx);
            }))
            .on_pinch(cx.listener(|this, event: &PinchEvent, _, cx| {
                cx.stop_propagation();
                this.set_card_height(this.row_height * (1. + event.delta), cx);
            }))
    }
}

/// Draws a subtle 24 px dot grid across the visible wall viewport (same technique as `flux-flows`).
fn paint_dot_grid(bounds: gpui::Bounds<gpui::Pixels>, color: gpui::Hsla, window: &mut Window) {
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    if width <= 1. || height <= 1. {
        return;
    }
    let dot = size(px(2.), px(2.));
    let mut y = 12.0f32;
    while y < height {
        let mut x = 12.0f32;
        while x < width {
            let at = bounds.origin + point(px(x), px(y));
            window.paint_quad(
                fill(gpui::Bounds::new(at, dot), color).corner_radii(Corners::all(px(1.))),
            );
            x += DOT_GRID_STEP;
        }
        y += DOT_GRID_STEP;
    }
}

fn render_wall_row(
    weak: &WeakEntity<BoardGallery>,
    row_idx: usize,
    gallery_focused: bool,
    dark_theme: bool,
    cx: &mut App,
) -> AnyElement {
    let Some(entity) = weak.upgrade() else {
        return div().into_any_element();
    };
    let ui = Theme::ui(cx);
    let row = entity.read(cx).wall_layout.rows.get(row_idx).cloned();
    let Some(row) = row else {
        return div().into_any_element();
    };
    let pad = wall_pad_x(entity.read(cx).wall_width.get());

    match row {
        GalleryWallRow::SectionHeader {
            label,
            count,
            first,
        } => div()
            .w_full()
            .px(px(pad))
            .pt(px(if first { 18. } else { 10. }))
            .pb(px(10.))
            .flex()
            .items_baseline()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.text_soft)
                    .child(label),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(ui.dim)
                    .child(count.to_string()),
            )
            .into_any_element(),
        GalleryWallRow::CardLine {
            items,
            gap,
            row_gap,
            ..
        } => {
            let is_last = row_idx + 1 == entity.read(cx).wall_layout.rows.len();
            let bottom_pad = if is_last { row_gap + 40. } else { row_gap };
            let mut cards = Vec::with_capacity(items.len());
            let mut queued_any = false;
            entity.update(cx, |gallery, cx| {
                let before_pending = gallery.snapshots.pending.len();
                for packed in &items {
                    cards.push(render_wall_card(
                        gallery,
                        packed,
                        gallery_focused,
                        dark_theme,
                        ui,
                        weak,
                        cx,
                    ));
                }
                queued_any = gallery.snapshots.pending.len() > before_pending;
            });
            if queued_any {
                let weak = weak.clone();
                cx.defer(move |cx| {
                    weak.update(cx, |gallery, cx| gallery.pump_snapshot_loads(cx))
                        .ok();
                });
            }
            div()
                .w_full()
                .px(px(pad))
                .pb(px(bottom_pad))
                .flex()
                .items_start()
                .gap(px(gap))
                .children(cards)
                .into_any_element()
        }
    }
}

fn render_wall_card(
    gallery: &mut BoardGallery,
    packed: &GalleryPackedCard,
    gallery_focused: bool,
    dark_theme: bool,
    ui: UiColors,
    weak: &WeakEntity<BoardGallery>,
    _cx: &App,
) -> AnyElement {
    let now = gallery.now_unix();
    let selected = gallery.selected == Some(packed.filtered_index);
    let matched = &gallery.filtered[packed.filtered_index];
    let board = &gallery.boards[matched.board_index];
    let snapshot = snapshot_for_fields(
        &gallery.loader,
        &mut gallery.snapshots,
        &board.id,
        board.snapshot_key.as_deref(),
        dark_theme,
        false,
    );
    let board_id = board.id.clone();
    let filtered_idx = packed.filtered_index;
    let weak_click = weak.clone();

    let card = div()
        .id(("gallery-card", packed.filtered_index))
        .group("gallery-card")
        .flex_none()
        .min_w_0()
        .w(px(packed.width))
        .overflow_hidden()
        .flex()
        .flex_col()
        .cursor_pointer()
        .on_click(move |event: &ClickEvent, window, cx| {
            weak_click
                .update(cx, |this, cx| {
                    this.selected = Some(filtered_idx);
                    if event.click_count() >= 2 {
                        cx.emit(GalleryEvent::OpenFullScreen {
                            id: board_id.clone(),
                        });
                    } else {
                        this.open_preview(&board_id, window, cx);
                    }
                })
                .ok();
        })
        .child(render_card_thumb(
            board,
            packed.thumb_height,
            snapshot,
            selected,
            gallery_focused,
            ui,
        ))
        .child(render_card_meta(board, matched, now, ui));
    gallery
        .moving_card(card, filtered_idx, Some(px(packed.thumb_height)), false)
        .into_any_element()
}

fn render_card_thumb(
    board: &crate::api::gallery::SavedBoardSummary,
    thumb_height: f32,
    snapshot: Option<std::sync::Arc<gpui::RenderImage>>,
    selected: bool,
    gallery_focused: bool,
    ui: UiColors,
) -> gpui::Div {
    let thumb_bg = if board.is_site {
        gpui::white()
    } else {
        ui.island
    };
    let border_color = if selected && gallery_focused {
        ui.focus_border
    } else if selected {
        ui.accent
    } else {
        UiColors::tint(ui.foreground, 0.13).blend(ui.island_border)
    };
    let card_shadow = vec![
        BoxShadow {
            color: UiColors::tint(ui.shadow, 0.12),
            offset: point(px(0.), px(3.)),
            blur_radius: px(12.),
            spread_radius: px(0.),
        },
        BoxShadow {
            color: UiColors::tint(ui.shadow, 0.06),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
        },
    ];
    let hover_border = UiColors::tint(ui.accent, 0.58);

    div()
        .relative()
        .w_full()
        .h(px(thumb_height))
        .rounded(px(RADIUS_MD + 1.))
        .overflow_hidden()
        .bg(thumb_bg)
        .border_1()
        .border_color(border_color)
        .when(selected && gallery_focused, |thumb| {
            thumb.shadow(flux_base::components::focus_ring_at(ui, 1., true))
        })
        .when(!(selected && gallery_focused), |thumb| {
            thumb.shadow(card_shadow)
        })
        .group_hover("gallery-card", move |s| s.border_color(hover_border))
        .child(match snapshot {
            Some(image) => img(image)
                .w_full()
                .h_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(icon(board.category.icon(), ui.dim).size(px(32.)))
                .into_any_element(),
        })
}

fn render_card_meta(
    board: &crate::api::gallery::SavedBoardSummary,
    matched: &crate::model::structs::gallery_match::GalleryMatch,
    now: i64,
    ui: UiColors,
) -> gpui::Div {
    let show_data = show_data_row(board.saved_at_unix, board.data_at_unix, now);
    let freshness = show_data
        .then(|| data_freshness(board.data_at_unix, now))
        .flatten();
    let sub_text = format!(
        "{} · {} · {}",
        board.category.label(),
        board.project_name,
        format_date(board.saved_at_unix, now)
    );

    div()
        .w_full()
        .min_w_0()
        .pt(px(8.))
        .px(px(2.))
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(div().text_size(px(13.5)).child(render_highlighted(
            &board.title,
            matched.title_match.as_ref(),
            ui.foreground,
            ui,
            FontWeight::MEDIUM,
        )))
        .child(
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(12.))
                .text_color(ui.text_muted)
                .children(board.agent_id.as_deref().map(|id| agent_mark(id, 12., ui)))
                .child(div().min_w_0().truncate().child(sub_text)),
        )
        .children(freshness.map(|info| {
            div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(11.5))
                .text_color(if info.stale { ui.text_muted } else { ui.dim })
                .when(info.stale, |row| {
                    row.child(
                        div()
                            .flex_none()
                            .size(px(5.))
                            .rounded(px(2.5))
                            .bg(UiColors::tint(ui.warning, 0.85)),
                    )
                })
                .child(div().min_w_0().truncate().child(info.label))
        }))
        .children(
            matched
                .snippet
                .as_ref()
                .map(|snip| div().text_size(px(11.5)).child(render_snippet(snip, ui))),
        )
}
