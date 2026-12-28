//! Virtualized sortable table view (`gpui::uniform_list`) for the gallery List mode.

use flux_base::api::Appearance;
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::motion;
use flux_base::theme::{Theme, UiColors};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, ObjectFit, ReadGlobal, ScrollStrategy,
    Window, canvas, div, img, px, uniform_list,
};

use crate::api::gallery::{GalleryEvent, ListColumn};
use crate::model::implementations::gallery_dates::{data_freshness, format_date};
use crate::model::implementations::gallery_layout::wall_pad_x;
use crate::ui::gallery::implementations::empty::{agent_mark, render_highlighted, render_snippet};
use crate::ui::gallery::implementations::snapshots::snapshot_for_fields;
use crate::ui::gallery::structs::board_gallery::BoardGallery;

const LIST_ROW_HEIGHT: f32 = 52.;
const LIST_MAX_WIDTH: f32 = 1160.;

impl BoardGallery {
    /// Renders the sortable table list view with virtualized rows.
    pub(in crate::ui::gallery) fn render_list(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let wall_width = self.wall_width.clone();
        let weak_resize = cx.weak_entity();
        let width = self.wall_width.get();
        let narrow = width <= 860.;
        let very_narrow = width <= 660.;
        let pad = wall_pad_x(width);
        let count = self.filtered.len();
        let focused = self.focus_handle.is_focused(window);
        let dark_theme = Theme::global(cx).appearance == Appearance::Dark;

        let rows = uniform_list(
            "gallery-table-rows",
            count,
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                let ui = Theme::ui(cx);
                let before_pending = this.snapshots.pending.len();
                let mut out = Vec::with_capacity(range.len());
                for idx in range {
                    out.push(render_list_row(
                        this,
                        idx,
                        narrow,
                        very_narrow,
                        focused,
                        dark_theme,
                        ui,
                        cx,
                    ));
                }
                if this.snapshots.pending.len() > before_pending {
                    let weak = cx.weak_entity();
                    cx.defer(move |cx| {
                        weak.update(cx, |gallery, cx| gallery.pump_snapshot_loads(cx))
                            .ok();
                    });
                }
                out
            }),
        )
        .track_scroll(self.table_scroll.clone())
        .size_full();

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .px(px(pad))
            .py(px(16.))
            .flex()
            .flex_col()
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
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .w_full()
                    .max_w(px(LIST_MAX_WIDTH))
                    .mx_auto()
                    .flex_1()
                    .min_h_0()
                    .rounded(px(12.))
                    .bg(ui.island)
                    .border_1()
                    .border_color(ui.island_border)
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(self.render_table_header(narrow, very_narrow, ui, cx))
                    .child(div().flex_1().min_h_0().child(rows)),
            )
    }

    fn render_table_header(
        &self,
        narrow: bool,
        very_narrow: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let project_w = if narrow { 74. } else { 96. };
        let data_w = if narrow { 82. } else { 96. };
        div()
            .flex_none()
            .w_full()
            .h(px(36.))
            .px(px(12.))
            .border_b_1()
            .border_color(ui.divider)
            .flex()
            .items_center()
            .gap(px(if narrow { 8. } else { 10. }))
            .child(self.col_header(ListColumn::Title, tr("Board name"), None, true, ui, cx))
            .when(!very_narrow, |row| {
                row.child(self.col_header(
                    ListColumn::Category,
                    tr("Kind"),
                    Some(86.),
                    false,
                    ui,
                    cx,
                ))
            })
            .child(self.col_header(
                ListColumn::Project,
                tr("Project"),
                Some(project_w),
                false,
                ui,
                cx,
            ))
            .when(!very_narrow, |row| {
                row.child(self.col_header(ListColumn::Agent, tr("Agent"), Some(96.), false, ui, cx))
            })
            .when(!narrow, |row| {
                row.child(self.col_header(
                    ListColumn::SavedAt,
                    tr("Created"),
                    Some(88.),
                    false,
                    ui,
                    cx,
                ))
            })
            .child(self.col_header(ListColumn::DataAt, tr("Data"), Some(data_w), false, ui, cx))
            .when(!narrow, |row| {
                row.child(self.col_header(
                    ListColumn::OpenedAt,
                    tr("Opened"),
                    Some(88.),
                    false,
                    ui,
                    cx,
                ))
            })
            .child(div().flex_none().w(px(28.)))
    }

    fn col_header(
        &self,
        column: ListColumn,
        label: &'static str,
        width: Option<f32>,
        grow: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let active = self.filters.list_column == column;
        let text = if active {
            format!(
                "{label}{}",
                if self.filters.list_ascending {
                    " ↑"
                } else {
                    " ↓"
                }
            )
        } else {
            label.to_string()
        };
        let mut cell = div()
            .id(("gallery-col", column as usize))
            .h_full()
            .flex()
            .items_center()
            .text_size(px(11.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if active {
                ui.accent_text
            } else {
                ui.text_muted
            })
            .whitespace_nowrap()
            .cursor_pointer()
            .hover(move |s| s.text_color(ui.foreground))
            .child(text)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.filters.toggle_list_column(column);
                this.rebuild(cx);
            }));
        if grow {
            cell = cell.flex_1().min_w(px(130.));
        } else if let Some(w) = width {
            cell = cell.flex_none().w(px(w));
        }
        div()
            .when(grow, |wrap| wrap.flex_1().min_w(px(130.)))
            .when(!grow, |wrap| wrap.flex_none().w(px(width.unwrap_or(90.))))
            .h_full()
            .child(cell)
    }

    pub(in crate::ui::gallery) fn reveal_list_index(&self, index: usize) {
        self.table_scroll
            .scroll_to_item(index, ScrollStrategy::Center);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_list_row(
    gallery: &mut BoardGallery,
    filtered_idx: usize,
    narrow: bool,
    very_narrow: bool,
    gallery_focused: bool,
    dark_theme: bool,
    ui: UiColors,
    cx: &mut Context<BoardGallery>,
) -> AnyElement {
    let now = gallery.now_unix();
    let selected = gallery.selected == Some(filtered_idx);
    let matched = &gallery.filtered[filtered_idx];
    let board = &gallery.boards[matched.board_index];
    let snapshot = snapshot_for_fields(
        &gallery.loader,
        &mut gallery.snapshots,
        &board.id,
        board.snapshot_key.as_deref(),
        dark_theme,
        false,
    );
    let freshness = data_freshness(board.data_at_unix, now);
    let saved_str = format_date(board.saved_at_unix, now);
    let opened_str = format_date(board.effective_opened_at(), now);
    let board_id = board.id.clone();
    let solo_id = board.id.clone();
    let project_w = if narrow { 74. } else { 96. };
    let data_w = if narrow { 82. } else { 96. };

    div()
        .id(("gallery-list-row", filtered_idx))
        .w_full()
        .h(px(LIST_ROW_HEIGHT))
        .px(px(12.))
        .border_b_1()
        .border_color(ui.divider)
        .flex()
        .items_center()
        .gap(px(if narrow { 8. } else { 10. }))
        .text_size(px(13.))
        .text_color(ui.text_soft)
        .cursor_pointer()
        .when(selected, |row| {
            row.bg(if gallery_focused {
                ui.list_selected
            } else {
                ui.list_selected_inactive
            })
        })
        .when(!selected, |row| row.hover(move |s| s.bg(ui.hover)))
        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
            this.selected = Some(filtered_idx);
            if event.click_count() >= 2 {
                cx.emit(GalleryEvent::OpenFullScreen {
                    id: board_id.clone(),
                });
            } else {
                this.open_preview(&board_id, window, cx);
            }
        }))
        .child(render_list_main_cell(gallery, filtered_idx, snapshot, ui))
        .when(!very_narrow, |row| {
            row.child(cell_text(board.category.label(), 86., ui.text_soft))
        })
        .child(cell_text(&board.project_name, project_w, ui.text_soft))
        .when(!very_narrow, |row| {
            row.child(render_list_agent_cell(board, ui))
        })
        .when(!narrow, |row| {
            row.child(cell_text(&saved_str, 88., ui.text_muted))
        })
        .child(render_list_data_cell(freshness, data_w, ui))
        .when(!narrow, |row| {
            row.child(cell_text(&opened_str, 88., ui.text_muted))
        })
        .child(render_list_solo_button(filtered_idx, solo_id, ui, cx))
        .into_any_element()
}

fn render_list_main_cell(
    gallery: &BoardGallery,
    index: usize,
    snapshot: Option<std::sync::Arc<gpui::RenderImage>>,
    ui: UiColors,
) -> Div {
    let matched = &gallery.filtered[index];
    let board = &gallery.boards[matched.board_index];
    let thumb_bg = if board.is_site {
        gpui::white()
    } else {
        ui.editor
    };
    div()
        .flex_1()
        .min_w(px(130.))
        .flex()
        .items_center()
        .gap(px(10.))
        .child(
            gallery.moving_card(
                div()
                    .flex_none()
                    .w(px(54.))
                    .h(px(36.))
                    .rounded(px(6.))
                    .overflow_hidden()
                    .bg(thumb_bg)
                    .border_1()
                    .border_color(ui.island_border)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(match snapshot {
                        Some(image) => img(image)
                            .w_full()
                            .h_full()
                            .object_fit(ObjectFit::Cover)
                            .into_any_element(),
                        None => icon(board.category.icon(), ui.dim)
                            .size(px(15.))
                            .into_any_element(),
                    }),
                index,
                None,
                false,
            ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(render_highlighted(
                    &board.title,
                    matched.title_match.as_ref(),
                    ui.foreground,
                    ui,
                    FontWeight::MEDIUM,
                ))
                .children(
                    matched
                        .snippet
                        .as_ref()
                        .map(|snip| div().text_size(px(11.5)).child(render_snippet(snip, ui))),
                ),
        )
}

fn render_list_agent_cell(board: &crate::api::gallery::SavedBoardSummary, ui: UiColors) -> Div {
    div()
        .flex_none()
        .w(px(96.))
        .flex()
        .items_center()
        .gap(px(6.))
        .overflow_hidden()
        .children(board.agent_id.as_deref().map(|id| agent_mark(id, 13., ui)))
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(board.resolved_agent_name().unwrap_or("—").to_string()),
        )
}

fn render_list_data_cell(
    freshness: Option<crate::model::structs::gallery_data_freshness::GalleryDataFreshness>,
    width: f32,
    ui: UiColors,
) -> Div {
    div()
        .flex_none()
        .w(px(width))
        .flex()
        .items_center()
        .gap(px(5.))
        .overflow_hidden()
        .text_color(match &freshness {
            Some(info) if info.stale => ui.text_muted,
            Some(_) => ui.text_soft,
            None => ui.dim,
        })
        .when(freshness.as_ref().is_some_and(|i| i.stale), |cell| {
            cell.child(
                div()
                    .flex_none()
                    .size(px(5.))
                    .rounded(px(2.5))
                    .bg(UiColors::tint(ui.warning, 0.85)),
            )
        })
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(freshness.map_or_else(|| "—".to_string(), |i| i.short_label)),
        )
}

fn render_list_solo_button(
    filtered_idx: usize,
    solo_id: String,
    ui: UiColors,
    cx: &mut Context<BoardGallery>,
) -> gpui::Stateful<Div> {
    div()
        .id(("gallery-list-solo", filtered_idx))
        .flex_none()
        .size(px(28.))
        .rounded(px(7.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(ui.pressed))
        .active(motion::press)
        .tooltip(ui::tooltip(tr("Full Screen"), None))
        .child(icon(IconName::Fit, ui.text_muted).size(px(14.)))
        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            cx.emit(GalleryEvent::OpenFullScreen {
                id: solo_id.clone(),
            });
        }))
}

fn cell_text(text: &str, width: f32, color: gpui::Hsla) -> Div {
    div()
        .flex_none()
        .w(px(width))
        .truncate()
        .text_color(color)
        .child(text.to_string())
}
