//! Inline quick-preview overlay (`.gview`) and delete-undo toast banner.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use flux_base::api::Appearance;
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion::{self, Appear};
use flux_base::theme::{Theme, UiColors};
use gpui::prelude::*;
use gpui::{
    AnyElement, Bounds, ClickEvent, Context, Div, Focusable, FontWeight, MouseButton,
    MouseDownEvent, ObjectFit, Pixels, ReadGlobal, ScrollWheelEvent, Stateful, Window, canvas, div,
    img, point, px,
};

use crate::api::gallery::{GalleryEvent, GalleryViewMode, SavedBoardSummary};
use crate::model::implementations::gallery_dates::{data_freshness, format_date};
use crate::model::implementations::gallery_filter::build_search_entry;
use crate::ui::gallery::enums::gallery_menu_kind::GalleryMenuKind;
use crate::ui::gallery::implementations::empty::agent_mark;
use crate::ui::gallery::implementations::keys::{CancelTitle, CommitTitle};
use crate::ui::gallery::implementations::snapshots::snapshot_for_fields;
use crate::ui::gallery::structs::board_gallery::BoardGallery;
use crate::ui::gallery::structs::gallery_undo_banner::GalleryUndoBanner;

const UNDO_TIMEOUT: Duration = Duration::from_secs(5);
const DOUBLE_CLICK_PROMOTE_WINDOW: Duration = Duration::from_millis(500);

impl BoardGallery {
    /// Returns the board currently open in the inline quick-preview overlay, if any.
    pub(in crate::ui::gallery) fn viewer_board(&self) -> Option<&SavedBoardSummary> {
        let id = self.viewer_id.as_deref()?;
        self.boards.iter().find(|b| b.id == id)
    }

    /// Position of the open viewer board inside `self.filtered`.
    pub(in crate::ui::gallery) fn viewer_filtered_index(&self) -> Option<usize> {
        let id = self.viewer_id.as_deref()?;
        self.filtered
            .iter()
            .position(|m| self.boards[m.board_index].id == id)
    }

    /// Steps to the previous (`delta = -1`) or next (`delta = 1`) board in the filtered list.
    pub(in crate::ui::gallery) fn step_viewer(
        &mut self,
        delta: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(cur) = self.viewer_filtered_index() else {
            return;
        };
        let next = cur as isize + delta;
        if next < 0 || next as usize >= self.filtered.len() {
            return;
        }
        let next_id = self.boards[self.filtered[next as usize].board_index]
            .id
            .clone();
        self.selected = Some(next as usize);
        self.open_preview(&next_id, window, cx);
    }

    pub(in crate::ui::gallery) fn close_viewer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.viewer_id.take().is_some() {
            self.last_preview_open = None;
            self.editing_title = false;
            self.menu = None;
            window.focus(&self.focus_handle);
            cx.notify();
        }
    }

    /// True when the viewer was just opened by click 1 of a double-click on a card.
    fn is_recent_preview_open(&self, id: &str) -> bool {
        self.last_preview_open
            .as_ref()
            .is_some_and(|(opened_id, at)| {
                opened_id == id && at.elapsed() <= DOUBLE_CLICK_PROMOTE_WINDOW
            })
    }

    pub(in crate::ui::gallery) fn start_title_edit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(title) = self.viewer_board().map(|b| b.title.clone()) else {
            return;
        };
        self.editing_title = true;
        self.viewer_title.update(cx, |input, cx| {
            input.set_text(&title, cx);
            input.select_all(cx);
        });
        window.focus(&self.viewer_title.focus_handle(cx));
        cx.notify();
    }

    pub(in crate::ui::gallery) fn commit_title_edit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.editing_title {
            return;
        }
        self.editing_title = false;
        let next_title = self.viewer_title.read(cx).text().trim().to_string();
        if !next_title.is_empty()
            && let Some(id) = self.viewer_id.clone()
            && let Some(pos) = self.boards.iter().position(|b| b.id == id)
            && self.boards[pos].title != next_title
        {
            let selected_id = self.selected_board_id();
            let anchor = self.current_wall_anchor_board();
            self.boards[pos].title = next_title.clone();
            if pos < self.search_index.len() {
                self.search_index[pos] = build_search_entry(&self.boards[pos]);
            }
            self.rebuild_preserving_state(selected_id, anchor, cx);
            cx.emit(GalleryEvent::Rename {
                id,
                title: next_title,
            });
        }
        window.focus(&self.focus_handle);
        cx.notify();
    }

    pub(in crate::ui::gallery) fn cancel_title_edit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editing_title = false;
        window.focus(&self.focus_handle);
        cx.notify();
    }

    pub(in crate::ui::gallery) fn apply_scope_change(
        &mut self,
        id: &str,
        shared: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(pos) = self.boards.iter().position(|b| b.id == id) else {
            return;
        };
        let selected_id = self.selected_board_id();
        let anchor = self.current_wall_anchor_board();
        if shared {
            if let Some(path) = self.boards[pos].project_path.take() {
                self.origin_project_paths.insert(id.to_string(), path);
            }
        } else if self.boards[pos].project_path.is_none() {
            let Some(restored_path) = self
                .origin_project_paths
                .get(id)
                .cloned()
                .or_else(|| self.current_project.clone())
            else {
                return;
            };
            self.boards[pos].project_path = Some(restored_path);
        }
        self.rebuild_preserving_state(selected_id, anchor, cx);
        cx.emit(GalleryEvent::SetScope {
            id: id.to_string(),
            shared,
        });
    }

    pub(in crate::ui::gallery) fn delete_board_with_undo(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.commit_pending_delete(cx);
        let Some(pos) = self.boards.iter().position(|b| b.id == id) else {
            return;
        };
        let selected_id = self.selected_board_id();
        let anchor = self.current_wall_anchor_board();
        let was_viewing = self.viewer_id.as_deref() == Some(id);
        let filtered_pos = self.viewer_filtered_index();
        let removed = self.boards.remove(pos);
        if pos < self.search_index.len() {
            self.search_index.remove(pos);
        }
        self.rebuild_preserving_state(selected_id, anchor, cx);

        if was_viewing {
            if let Some(idx) = filtered_pos {
                let next_idx = if idx < self.filtered.len() {
                    Some(idx)
                } else {
                    self.filtered.len().checked_sub(1)
                };
                if let Some(target) = next_idx {
                    let next_id = self.boards[self.filtered[target].board_index].id.clone();
                    self.viewer_id = Some(next_id);
                    self.selected = Some(target);
                } else {
                    self.viewer_id = None;
                    self.last_preview_open = None;
                    self.editing_title = false;
                    window.focus(&self.focus_handle);
                }
            } else {
                self.close_viewer(window, cx);
            }
        }
        cx.emit(GalleryEvent::ScheduleDelete { id: id.to_string() });

        let dismiss_task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(UNDO_TIMEOUT).await;
            let _ = this.update(cx, |this, cx| {
                this.commit_pending_delete(cx);
            });
        });
        self.undo = Some(GalleryUndoBanner {
            board: removed,
            original_index: pos,
            _dismiss_task: dismiss_task,
        });
        cx.notify();
    }

    pub(in crate::ui::gallery) fn undo_delete(&mut self, cx: &mut Context<Self>) {
        let Some(undo) = self.undo.take() else {
            return;
        };
        let selected_id = self.selected_board_id();
        let anchor = self.current_wall_anchor_board();
        let at = undo.original_index.min(self.boards.len());
        let restored = undo.board;
        let restored_id = restored.id.clone();
        let entry = build_search_entry(&restored);
        self.boards.insert(at, restored);
        if at <= self.search_index.len() {
            self.search_index.insert(at, entry);
        } else {
            self.search_index.push(entry);
        }
        self.rebuild_preserving_state(selected_id, anchor, cx);
        cx.emit(GalleryEvent::CancelDelete { id: restored_id });
        cx.notify();
    }

    /// Renders the inline quick-preview overlay when a board is open.
    pub(in crate::ui::gallery) fn render_viewer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let idx = self.viewer_filtered_index()?;
        let total = self.filtered.len();
        let board_idx = self.filtered[idx].board_index;
        let prev_idx = idx.checked_sub(1).map(|i| self.filtered[i].board_index);
        let next_idx = self.filtered.get(idx + 1).map(|m| m.board_index);

        let ui = Theme::ui(cx);
        let dark_theme = Theme::global(cx).appearance == Appearance::Dark;
        let [main_img, prev_img, next_img] =
            self.load_viewer_snapshots(board_idx, prev_idx, next_idx, dark_theme, cx);

        let board = &self.boards[board_idx];
        let prev = prev_idx.map(|i| &self.boards[i]);
        let next = next_idx.map(|i| &self.boards[i]);
        let viewport = window.viewport_size();
        let (card_w, card_h) = compute_stage_box(
            board.aspect_ratio(),
            f32::from(viewport.width),
            f32::from(viewport.height),
        );
        let show_peeks = f32::from(viewport.width) > 960.;

        let overlay = div()
            .id("gallery-viewer-overlay")
            .occlude()
            .absolute()
            .inset_0()
            .bg(UiColors::tint(ui.editor, 0.94))
            .flex()
            .flex_col()
            .on_scroll_wheel(|_: &ScrollWheelEvent, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.close_menu(cx);
                    if this.editing_title {
                        this.commit_title_edit(window, cx);
                    }
                }),
            )
            .child(self.render_viewer_header(board, idx + 1, total, ui, cx))
            .child(self.render_viewer_stage(
                board,
                main_img,
                (card_w, card_h),
                show_peeks,
                prev.zip(Some(prev_img)),
                next.zip(Some(next_img)),
                ui,
                cx,
            ))
            .child(self.render_viewer_footer(board, ui, cx));

        Some(
            Appear::fade()
                .apply("gallery-viewer-appear", overlay)
                .into_any_element(),
        )
    }

    fn load_viewer_snapshots(
        &mut self,
        board_idx: usize,
        prev_idx: Option<usize>,
        next_idx: Option<usize>,
        dark_theme: bool,
        cx: &mut Context<Self>,
    ) -> [Option<std::sync::Arc<gpui::RenderImage>>; 3] {
        let before_pending = self.snapshots.pending.len();
        let main_img = {
            let b = &self.boards[board_idx];
            snapshot_for_fields(
                &self.loader,
                &mut self.snapshots,
                &b.id,
                b.snapshot_key.as_deref(),
                dark_theme,
                true,
            )
        };
        let prev_img = prev_idx.and_then(|i| {
            let b = &self.boards[i];
            snapshot_for_fields(
                &self.loader,
                &mut self.snapshots,
                &b.id,
                b.snapshot_key.as_deref(),
                dark_theme,
                false,
            )
        });
        let next_img = next_idx.and_then(|i| {
            let b = &self.boards[i];
            snapshot_for_fields(
                &self.loader,
                &mut self.snapshots,
                &b.id,
                b.snapshot_key.as_deref(),
                dark_theme,
                false,
            )
        });
        if self.snapshots.pending.len() > before_pending {
            let weak = cx.weak_entity();
            cx.defer(move |cx| {
                weak.update(cx, |gallery, cx| gallery.pump_snapshot_loads(cx))
                    .ok();
            });
        }
        [main_img, prev_img, next_img]
    }

    fn render_viewer_header(
        &self,
        board: &SavedBoardSummary,
        position: usize,
        total: usize,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let back_label = match self.mode {
            GalleryViewMode::Wall => tr("Wall"),
            GalleryViewMode::List => tr("List"),
        };
        let now = self.now_unix();
        let mut sub = format!(
            "{} · {} · {}",
            board.category.label(),
            board.project_name,
            format_date(board.saved_at_unix, now)
        );
        if let Some(info) = data_freshness(board.data_at_unix, now) {
            sub.push_str(" · ");
            sub.push_str(&info.label);
        }

        div()
            .flex_none()
            .h(px(54.))
            .px(px(18.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .id("gallery-viewer-back")
                    .h(px(30.))
                    .pl(px(7.))
                    .pr(px(10.))
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.text_soft)
                    .cursor_pointer()
                    .hover(move |s| s.bg(ui.hover).text_color(ui.foreground))
                    .active(motion::press)
                    .child(icon(IconName::ChevronLeft, ui.text_muted).size(px(15.)))
                    .child(back_label)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.close_viewer(window, cx);
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(self.render_viewer_title(board, ui, cx))
                    .child(
                        div()
                            .mt(px(1.))
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_size(px(12.))
                            .text_color(ui.text_muted)
                            .children(board.agent_id.as_deref().map(|id| agent_mark(id, 12., ui)))
                            .child(sub),
                    ),
            )
            .child(
                div()
                    .min_w(px(56.))
                    .text_right()
                    .text_size(px(12.))
                    .text_color(ui.text_muted)
                    .child(format!("{position} / {total}")),
            )
    }

    fn render_viewer_title(
        &self,
        board: &SavedBoardSummary,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.editing_title {
            return div()
                .key_context("BoardGalleryTitle")
                .w(px(340.))
                .max_w_full()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_action(cx.listener(|this, _: &CommitTitle, window, cx| {
                    this.commit_title_edit(window, cx);
                }))
                .on_action(cx.listener(|this, _: &CancelTitle, window, cx| {
                    this.cancel_title_edit(window, cx);
                }))
                .child(self.viewer_title.clone())
                .into_any_element();
        }
        div()
            .id("gallery-viewer-title")
            .max_w(px(460.))
            .px(px(8.))
            .py(px(2.))
            .rounded(px(7.))
            .flex()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .hover(move |s| s.bg(ui.hover))
            .tooltip(ui::tooltip(tr("Rename"), None))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(14.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.foreground)
                    .child(board.title.clone()),
            )
            .child(icon(IconName::Pencil, ui.dim).size(px(12.)))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.start_title_edit(window, cx);
            }))
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_viewer_stage(
        &self,
        board: &SavedBoardSummary,
        main_img: Option<std::sync::Arc<gpui::RenderImage>>,
        (card_w, card_h): (f32, f32),
        show_peeks: bool,
        prev: Option<(
            &SavedBoardSummary,
            Option<std::sync::Arc<gpui::RenderImage>>,
        )>,
        next: Option<(
            &SavedBoardSummary,
            Option<std::sync::Arc<gpui::RenderImage>>,
        )>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let has_prev = prev.is_some();
        let has_next = next.is_some();
        let stage_board_id = board.id.clone();
        div()
            .id("gallery-viewer-stage")
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_center()
            .px(px(64.))
            .py(px(8.))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if event.click_count() >= 2 && this.is_recent_preview_open(&stage_board_id) {
                    cx.emit(GalleryEvent::OpenFullScreen {
                        id: stage_board_id.clone(),
                    });
                } else {
                    this.close_viewer(window, cx);
                }
            }))
            .children(
                show_peeks
                    .then(|| {
                        prev.map(|(b, pic)| peek_card("gallery-peek-prev", true, b, pic, ui, cx))
                    })
                    .flatten(),
            )
            .children(
                show_peeks
                    .then(|| {
                        next.map(|(b, pic)| peek_card("gallery-peek-next", false, b, pic, ui, cx))
                    })
                    .flatten(),
            )
            .child(viewer_center_card(
                board,
                main_img,
                (card_w, card_h),
                ui,
                cx,
            ))
            .when(has_prev, |stage| {
                stage.child(viewer_nav_button(true, ui, cx))
            })
            .when(has_next, |stage| {
                stage.child(viewer_nav_button(false, ui, cx))
            })
    }

    fn render_viewer_footer(
        &self,
        board: &SavedBoardSummary,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let can_refresh = board.data_at_unix.is_some();
        div()
            .flex_none()
            .w_full()
            .px(px(16.))
            .pt(px(6.))
            .pb(px(18.))
            .flex()
            .justify_center()
            .child(
                div()
                    .id("gallery-viewer-bar")
                    .p(px(5.))
                    .rounded(px(13.))
                    .bg(ui.elevated)
                    .border_1()
                    .border_color(ui.elevated_border)
                    .shadow(ui::popover_shadow(ui))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_center()
                    .gap(px(5.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(viewer_solo_button(board.id.clone(), ui, cx))
                    .child(viewer_ask_button(ui, cx))
                    .when(can_refresh, |bar| {
                        bar.child(viewer_refresh_button(board.id.clone(), ui, cx))
                    })
                    .child(div().w(px(1.)).h(px(18.)).mx(px(2.)).bg(ui.divider))
                    .child(viewer_more_button(ui, cx)),
            )
    }

    /// Renders the delete-undo toast banner at the bottom center of the gallery when active.
    pub(in crate::ui::gallery) fn render_undo_banner(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let undo = self.undo.as_ref()?;
        let ui = Theme::ui(cx);
        let bottom = if self.viewer_id.is_some() { 76. } else { 20. };
        let message = trf("Board “{0}” deleted", &[&undo.board.title]);

        let banner = div()
            .id("gallery-undo-banner")
            .occlude()
            .px(px(14.))
            .py(px(8.))
            .rounded(px(11.))
            .bg(ui.elevated)
            .border_1()
            .border_color(ui.elevated_border)
            .shadow(ui::popover_shadow(ui))
            .flex()
            .items_center()
            .gap(px(12.))
            .text_size(px(13.))
            .text_color(ui.foreground)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(message)
            .child(
                div()
                    .id("gallery-undo-action")
                    .h(px(26.))
                    .px(px(10.))
                    .rounded(px(7.))
                    .bg(ui.accent_soft)
                    .text_color(ui.accent_text)
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .cursor_pointer()
                    .active(motion::press)
                    .child(icon(IconName::Rollback, ui.accent_text).size(px(13.)))
                    .child(tr("Undo delete"))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.undo_delete(cx);
                    })),
            );

        Some(
            div()
                .absolute()
                .bottom(px(bottom))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(Appear::pop((0.5, 1.)).apply("gallery-undo-pop", banner))
                .into_any_element(),
        )
    }
}

fn viewer_center_card(
    board: &SavedBoardSummary,
    main_img: Option<std::sync::Arc<gpui::RenderImage>>,
    (card_w, card_h): (f32, f32),
    ui: UiColors,
    cx: &mut Context<BoardGallery>,
) -> Stateful<Div> {
    let thumb_bg = if board.is_site {
        gpui::white()
    } else {
        ui.island
    };
    let card_board_id = board.id.clone();
    div()
        .id("gallery-viewer-card")
        .w(px(card_w))
        .h(px(card_h))
        .rounded(px(13.))
        .overflow_hidden()
        .bg(thumb_bg)
        .border_1()
        .border_color(ui.elevated_border)
        .shadow(ui::popover_shadow(ui))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(move |_, event: &ClickEvent, _, cx| {
            cx.stop_propagation();
            if event.click_count() >= 2 {
                cx.emit(GalleryEvent::OpenFullScreen {
                    id: card_board_id.clone(),
                });
            }
        }))
        .child(match main_img {
            Some(image) => img(image)
                .w_full()
                .h_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => icon(board.category.icon(), ui.dim)
                .size(px(48.))
                .into_any_element(),
        })
}

fn viewer_solo_button(
    board_id: String,
    ui: UiColors,
    cx: &mut Context<BoardGallery>,
) -> Stateful<Div> {
    div()
        .id("gallery-viewer-solo")
        .h(px(30.))
        .px(px(11.))
        .rounded(px(8.))
        .bg(ui.accent)
        .text_color(ui.accent_label())
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .gap(px(6.))
        .cursor_pointer()
        .hover(move |s| s.bg(motion::mix(ui.accent, gpui::black(), 0.07)))
        .active(motion::press)
        .child(icon(IconName::Fit, ui.accent_label()).size(px(14.)))
        .child(tr("Full Screen"))
        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
            cx.emit(GalleryEvent::OpenFullScreen {
                id: board_id.clone(),
            });
        }))
}

fn viewer_ask_button(ui: UiColors, cx: &mut Context<BoardGallery>) -> Stateful<Div> {
    let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::default();
    let measured = bounds.clone();
    div()
        .id("gallery-viewer-ask")
        .relative()
        .h(px(30.))
        .px(px(10.))
        .rounded(px(8.))
        .text_color(ui.foreground)
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .gap(px(6.))
        .cursor_pointer()
        .hover(move |s| s.bg(ui.hover))
        .active(motion::press)
        .child(
            canvas(move |at, _, _| measured.set(at), |_, _, _, _| {})
                .absolute()
                .inset_0(),
        )
        .child(icon(IconName::Chat, ui.text_muted).size(px(14.)))
        .child(tr("Ask Agent"))
        .child(icon(IconName::ChevronDown, ui.dim).size(px(12.)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                let at = bounds.get();
                this.toggle_menu(
                    GalleryMenuKind::ViewerAsk,
                    point(at.left(), at.top() - px(6.)),
                    true,
                    window,
                    cx,
                );
            }),
        )
}

fn viewer_refresh_button(
    refresh_id: String,
    ui: UiColors,
    cx: &mut Context<BoardGallery>,
) -> Stateful<Div> {
    div()
        .id("gallery-viewer-refresh")
        .h(px(30.))
        .px(px(10.))
        .rounded(px(8.))
        .text_color(ui.foreground)
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .flex()
        .items_center()
        .gap(px(6.))
        .cursor_pointer()
        .hover(move |s| s.bg(ui.hover))
        .active(motion::press)
        .child(icon(IconName::Refresh, ui.text_muted).size(px(14.)))
        .child(tr("Refresh Data"))
        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
            cx.emit(GalleryEvent::RefreshData {
                id: refresh_id.clone(),
            });
        }))
}

fn viewer_more_button(ui: UiColors, cx: &mut Context<BoardGallery>) -> Stateful<Div> {
    let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::default();
    let measured = bounds.clone();
    div()
        .id("gallery-viewer-more")
        .relative()
        .size(px(30.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(ui.hover))
        .active(motion::press)
        .tooltip(ui::tooltip(tr("More"), None))
        .child(
            canvas(move |at, _, _| measured.set(at), |_, _, _, _| {})
                .absolute()
                .inset_0(),
        )
        .child(icon(IconName::More, ui.text_muted).size(px(15.)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                let at = bounds.get();
                this.toggle_menu(
                    GalleryMenuKind::ViewerMore,
                    point(at.left(), at.top() - px(6.)),
                    true,
                    window,
                    cx,
                );
            }),
        )
}

fn compute_stage_box(aspect_ratio: f32, viewport_w: f32, viewport_h: f32) -> (f32, f32) {
    let margin_x = if viewport_w <= 860. { 64. } else { 220. };
    let room_w = (viewport_w - margin_x).clamp(240., 1120.);
    let room_h = (viewport_h - 210.).clamp(200., 760.);
    let mut w = room_w;
    let mut h = w / aspect_ratio.max(0.2);
    if h > room_h {
        h = room_h;
        w = h * aspect_ratio.max(0.2);
    }
    (w.round(), h.round())
}

fn viewer_nav_button(prev: bool, ui: UiColors, cx: &mut Context<BoardGallery>) -> Stateful<Div> {
    let (id, glyph, delta, tip) = if prev {
        (
            "gallery-viewer-prev",
            IconName::ChevronLeft,
            -1isize,
            tr("Previous board"),
        )
    } else {
        (
            "gallery-viewer-next",
            IconName::ChevronRight,
            1isize,
            tr("Next board"),
        )
    };
    div()
        .id(id)
        .absolute()
        .when(prev, |b| b.left(px(16.)))
        .when(!prev, |b| b.right(px(16.)))
        .size(px(36.))
        .rounded(px(18.))
        .bg(ui.elevated)
        .border_1()
        .border_color(ui.elevated_border)
        .shadow(ui::popover_shadow(ui))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |s| s.bg(ui.hover))
        .active(motion::press)
        .tooltip(ui::tooltip(tip, None))
        .child(icon(glyph, ui.foreground).size(px(16.)))
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            this.step_viewer(delta, window, cx);
        }))
}

fn peek_card(
    id: &'static str,
    left: bool,
    board: &SavedBoardSummary,
    pic: Option<std::sync::Arc<gpui::RenderImage>>,
    ui: UiColors,
    cx: &mut Context<BoardGallery>,
) -> Stateful<Div> {
    let delta = if left { -1isize } else { 1isize };
    let bg = if board.is_site {
        gpui::white()
    } else {
        ui.island
    };
    div()
        .id(id)
        .absolute()
        .when(left, |p| p.left(px(-140.)))
        .when(!left, |p| p.right(px(-140.)))
        .w(px(180.))
        .h(px(280.))
        .rounded(px(12.))
        .overflow_hidden()
        .bg(bg)
        .border_1()
        .border_color(ui.island_border)
        .opacity(0.45)
        .cursor_pointer()
        .hover(|s| s.opacity(0.82))
        .flex()
        .items_center()
        .justify_center()
        .child(match pic {
            Some(image) => img(image)
                .w_full()
                .h_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => icon(board.category.icon(), ui.dim)
                .size(px(26.))
                .into_any_element(),
        })
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            this.step_viewer(delta, window, cx);
        }))
}
