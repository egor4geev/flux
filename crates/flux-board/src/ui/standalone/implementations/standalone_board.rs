//! Core [`StandaloneBoard`](crate::ui::standalone::StandaloneBoard) gpui view: lifecycle,
//! snapshot loading via gallery's [`BoardSnapshotLoader`], host bounds emission, and keyboard handling.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flux_base::api::Appearance;
use flux_base::i18n::tr;
use flux_base::icons::IconName;
use flux_base::theme::{Theme, UiColors};
use gpui::prelude::*;
use gpui::{
    App, Bounds, Context, EventEmitter, FocusHandle, Focusable, Pixels, Point, ReadGlobal, Render,
    RenderImage, Window, div, px,
};

use crate::api::BoardNetworkView;
use crate::api::gallery::{BoardSnapshotLoader, SavedBoardSummary, SnapshotRequest};
use crate::api::standalone::{
    StandaloneChatTarget, StandaloneEvent, StandalonePageBounds, StandaloneRefreshStatus,
};
use crate::model::implementations::gallery_dates::now_unix_seconds;
use crate::model::implementations::standalone_session::build_refresh_prompt;
use crate::model::structs::standalone_session::StandaloneSession;
use crate::ui::gallery::decode_snapshot_bytes;
use crate::ui::panel::render_network_bar;
use crate::ui::standalone::enums::standalone_bar_mode::StandaloneBarMode;
use crate::ui::standalone::implementations::keys::{
    Back, FirstBoard, LastBoard, MenuConfirm, MenuDown, MenuUp, NextBoard, PrevBoard,
    RequestRefresh, ToggleBar,
};
use crate::ui::standalone::structs::standalone_board::StandaloneBoard;
use crate::ui::standalone::structs::standalone_handoff::StandaloneHandoff;
use crate::ui::standalone::structs::standalone_motion::StandaloneMotion;

const STANDALONE_MAX_SIDE: u32 = 1800;
/// Minimum delay before `Enter` can confirm a page-initiated ask prompt (prevents accidental send).
pub(in crate::ui::standalone) const PAGE_ASK_ENTER_COOLDOWN: Duration = Duration::from_millis(600);

impl EventEmitter<StandaloneEvent> for StandaloneBoard {}

impl Focusable for StandaloneBoard {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl StandaloneBoard {
    /// Opens a standalone full-screen view over `neighbors` starting at `index`.
    pub fn new(
        neighbors: Vec<SavedBoardSummary>,
        index: usize,
        loader: Option<Arc<dyn BoardSnapshotLoader>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let session = StandaloneSession::new(neighbors, index);
        let focus_handle = cx.focus_handle();
        let release = cx.on_release(|this: &mut Self, cx| {
            this.drop_owned_snapshot(cx);
        });
        let opened_id = session.current_id().map(str::to_string);
        window.focus(&focus_handle);

        let view = Self {
            session,
            loader,
            snapshot: None,
            snapshot_owned: false,
            snapshot_tag: None,
            bar_mode: StandaloneBarMode::Normal,
            ask_menu: None,
            quiet_bar: false,
            network: BoardNetworkView::default(),
            reveal_pending_url: false,
            viewport_bounds: Rc::new(Cell::new(Bounds::default())),
            page_bounds: Rc::new(Cell::new(Bounds::default())),
            motion: StandaloneMotion::default(),
            now_override: None,
            focus_handle,
            _load_task: None,
            _release: release,
        };
        if let Some(id) = opened_id {
            let weak = cx.weak_entity();
            cx.defer(move |cx| {
                weak.update(cx, |_, cx| {
                    cx.emit(StandaloneEvent::MarkOpened { id });
                })
                .ok();
            });
        }
        view
    }

    /// Seeds the initial snapshot and starts the opening transition from the gallery card/preview.
    pub fn with_opening(mut self, handoff: StandaloneHandoff, dark_theme: bool) -> Self {
        if let Some(image) = handoff.snapshot {
            self.snapshot = Some(image);
            self.snapshot_owned = false;
            if handoff.snapshot_high_res
                && let Some(key) = self.session.current().and_then(|b| b.snapshot_key.clone())
            {
                self.snapshot_tag = Some((key, dark_theme));
            }
        }
        let origin = handoff
            .origin_bounds
            .map(|bounds| (bounds, handoff.origin_radius));
        self.motion.start_opening(origin);
        self
    }

    /// Primes the active board's snapshot from an already-decoded gallery cache entry (e.g. after
    /// neighbor navigation) so the view avoids flashing the icon placeholder while upgrading.
    pub fn prime_snapshot(
        &mut self,
        image: Option<Arc<RenderImage>>,
        high_res: bool,
        dark_theme: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(image) = image else {
            return;
        };
        self.drop_owned_snapshot(cx);
        self.snapshot = Some(image);
        self.snapshot_owned = false;
        if high_res && let Some(key) = self.session.current().and_then(|b| b.snapshot_key.clone()) {
            self.snapshot_tag = Some((key, dark_theme));
            self._load_task = None;
        }
        cx.notify();
    }

    /// True while the opening transition is still running (native page stays behind GPUI).
    pub fn is_opening(&self) -> bool {
        self.motion.is_opening()
    }

    /// Begins the inert closing transition back to `target` (live gallery card lookup).
    /// Returns `false` when Reduce Motion / Animations Off is active so the host drops immediately.
    pub fn begin_closing(
        &mut self,
        target: Option<crate::ui::standalone::TargetRectLookup>,
        cx: &mut Context<Self>,
    ) -> bool {
        self.ask_menu = None;
        self.bar_mode = StandaloneBarMode::Normal;
        self.session.set_page_ready(false);
        let stage = self.page_bounds.get();
        let fallback = (f32::from(stage.size.width) > 1. && f32::from(stage.size.height) > 1.)
            .then_some((
                stage,
                if self.session.is_phone_layout() {
                    26.
                } else {
                    0.
                },
            ));
        let started = self.motion.start_closing(fallback, target);
        if started {
            cx.notify();
        }
        started
    }

    fn drop_owned_snapshot(&mut self, cx: &mut App) {
        if let Some(image) = self.snapshot.take()
            && self.snapshot_owned
            && Arc::strong_count(&image) == 1
        {
            cx.drop_image(image, None);
        }
        self.snapshot_owned = false;
    }

    pub fn current_id(&self) -> Option<&str> {
        self.session.current_id()
    }

    pub fn index(&self) -> usize {
        self.session.index()
    }

    /// True only when a live native page can receive input behind the stage.
    pub fn page_ready(&self) -> bool {
        self.session.page_ready()
    }

    /// Host updates the inline network permission state for the active standalone page.
    pub fn set_network_view(&mut self, view: BoardNetworkView, cx: &mut Context<Self>) {
        if self.network == view {
            return;
        }
        let prev_token = self.network.pending.as_ref().map(|p| p.token);
        let next_token = view.pending.as_ref().map(|p| p.token);
        if prev_token != next_token {
            self.reveal_pending_url = false;
        }
        if view.pending.is_some() {
            self.quiet_bar = false;
        }
        self.network = view;
        cx.notify();
    }

    pub(in crate::ui::standalone) fn toggle_reveal_pending_url(&mut self, cx: &mut Context<Self>) {
        self.reveal_pending_url = !self.reveal_pending_url;
        cx.notify();
    }

    fn render_network_strip(
        &self,
        window: &Window,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let width = f32::from(window.viewport_size().width);
        let height = f32::from(window.viewport_size().height);
        let weak_action = cx.weak_entity();
        let weak_reveal = cx.weak_entity();
        render_network_bar(
            "standalone",
            &self.network,
            self.reveal_pending_url,
            (width, (height - 56.).max(180.)),
            ui,
            Rc::new(move |action, _, cx| {
                weak_action
                    .update(cx, |_, cx| cx.emit(StandaloneEvent::Network(action)))
                    .ok();
            }),
            Rc::new(move |_, cx| {
                weak_reveal
                    .update(cx, |this, cx| this.toggle_reveal_pending_url(cx))
                    .ok();
            }),
        )
    }

    /// Host notifies whether the native web page rendered its first frame over the stage.
    pub fn set_page_ready(&mut self, ready: bool, cx: &mut Context<Self>) {
        if self.session.page_ready() != ready {
            self.session.set_page_ready(ready);
            if ready {
                self.motion.start_reveal();
            }
            cx.notify();
        }
    }

    /// Replaces the displayed fallback snapshot with a freshly captured live frame of the current
    /// standalone page (for example right after an approved `fluxFetch` updates the DOM).
    pub fn set_live_snapshot(&mut self, bytes: Arc<[u8]>, cx: &mut Context<Self>) {
        let Some(expected_id) = self.session.current_id().map(str::to_owned) else {
            return;
        };
        let dark = Theme::global(cx).appearance == Appearance::Dark;
        if let Some(key) = self.session.current().and_then(|b| b.snapshot_key.clone()) {
            self.snapshot_tag = Some((key, dark));
        }
        self._load_task = Some(cx.spawn(async move |this, cx| {
            let decoded = cx
                .background_executor()
                .spawn(
                    async move { decode_snapshot_bytes(&bytes, "image/png", STANDALONE_MAX_SIDE) },
                )
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.session.current_id() != Some(expected_id.as_str()) {
                    if let Some(img) = decoded {
                        cx.drop_image(img, None);
                    }
                    return;
                }
                if let Some(decoded) = decoded {
                    this.drop_owned_snapshot(cx);
                    this.snapshot = Some(decoded);
                    this.snapshot_owned = true;
                    cx.notify();
                }
            });
        }));
    }

    /// Host updates a board's metadata (e.g. fresh `data_at_unix` or renamed title).
    pub fn upsert_board(&mut self, board: SavedBoardSummary, cx: &mut Context<Self>) {
        if self.session.upsert_board(board) {
            cx.notify();
        }
    }

    /// Host confirms data refresh completed for `id`.
    pub fn mark_refreshed(
        &mut self,
        id: &str,
        new_data_at_unix: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        if self.session.mark_refreshed(id, new_data_at_unix) {
            cx.notify();
        }
    }

    /// Host reports that a data refresh request failed.
    pub fn mark_refresh_failed(&mut self, id: &str, reason: String, cx: &mut Context<Self>) {
        self.session.mark_refresh_failed(id, reason);
        cx.notify();
    }

    /// Shows the inline confirmation strip when a page requests asking the agent `prompt`.
    pub fn show_page_ask(&mut self, prompt: impl Into<String>, cx: &mut Context<Self>) {
        self.ask_menu = None;
        self.quiet_bar = false;
        self.bar_mode = StandaloneBarMode::PageAsk {
            prompt: prompt.into(),
            shown_at: Instant::now(),
        };
        cx.notify();
    }

    /// Overrides the reference clock (Unix seconds) for deterministic dates in tests/scenarios.
    pub fn set_now_unix(&mut self, now_unix: i64, cx: &mut Context<Self>) {
        self.now_override = Some(now_unix);
        cx.notify();
    }

    pub(in crate::ui::standalone) fn now_unix(&self) -> i64 {
        self.now_override.unwrap_or_else(now_unix_seconds)
    }

    pub(in crate::ui::standalone) fn emit_back(&mut self, cx: &mut Context<Self>) {
        self.ask_menu = None;
        self.bar_mode = StandaloneBarMode::Normal;
        let last_id = self.session.current_id().unwrap_or_default().to_string();
        cx.emit(StandaloneEvent::Back { last_id });
    }

    pub(in crate::ui::standalone) fn step_neighbor(
        &mut self,
        delta: isize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((id, index)) = self.session.step(delta) {
            self.after_navigate(id, index, window, cx);
        }
    }

    pub(in crate::ui::standalone) fn jump_neighbor(
        &mut self,
        target: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((id, index)) = self.session.jump(target) {
            self.after_navigate(id, index, window, cx);
        }
    }

    fn after_navigate(
        &mut self,
        id: String,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.ask_menu = None;
        self.bar_mode = StandaloneBarMode::Normal;
        self.network = BoardNetworkView::default();
        self.reveal_pending_url = false;
        self.drop_owned_snapshot(cx);
        self.snapshot_tag = None;
        self._load_task = None;
        self.page_bounds.set(Bounds::default());
        self.motion.reset_for_navigation();
        window.focus(&self.focus_handle);
        cx.emit(StandaloneEvent::Navigated {
            id: id.clone(),
            index,
        });
        cx.emit(StandaloneEvent::MarkOpened { id });
        cx.notify();
    }

    pub fn open_refresh_confirm(&mut self, cx: &mut Context<Self>) {
        if !self.session.can_refresh()
            || matches!(
                self.session.refresh_status(),
                StandaloneRefreshStatus::Refreshing
            )
        {
            return;
        }
        self.ask_menu = None;
        self.quiet_bar = false;
        self.bar_mode = StandaloneBarMode::RefreshConfirm;
        cx.notify();
    }

    pub(in crate::ui::standalone) fn confirm_refresh(
        &mut self,
        target: StandaloneChatTarget,
        cx: &mut Context<Self>,
    ) {
        let Some(board) = self.session.current().cloned() else {
            return;
        };
        let prompt = build_refresh_prompt(&board);
        self.bar_mode = StandaloneBarMode::Normal;
        self.session.begin_refresh();
        cx.emit(StandaloneEvent::RefreshData {
            id: board.id,
            target,
            prompt,
        });
        cx.notify();
    }

    pub(in crate::ui::standalone) fn confirm_page_ask(
        &mut self,
        target: StandaloneChatTarget,
        cx: &mut Context<Self>,
    ) {
        let StandaloneBarMode::PageAsk { prompt, .. } =
            std::mem::replace(&mut self.bar_mode, StandaloneBarMode::Normal)
        else {
            return;
        };
        if let Some(id) = self.session.current_id().map(str::to_string) {
            cx.emit(StandaloneEvent::AskAgent {
                id,
                target,
                prompt: Some(prompt),
            });
        }
        cx.notify();
    }

    pub(in crate::ui::standalone) fn toggle_ask_menu(
        &mut self,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if self.ask_menu.is_some() {
            self.ask_menu = None;
        } else {
            self.ask_menu = Some((position, 0));
        }
        cx.notify();
    }

    pub(in crate::ui::standalone) fn close_ask_menu(&mut self, cx: &mut Context<Self>) {
        if self.ask_menu.take().is_some() {
            cx.notify();
        }
    }

    pub(in crate::ui::standalone) fn ask_menu_options(
        &self,
    ) -> Vec<(IconName, &'static str, StandaloneChatTarget)> {
        let mut opts = Vec::new();
        if self
            .session
            .current()
            .and_then(|b| b.chat_title.as_deref())
            .is_some_and(|s| !s.is_empty())
        {
            opts.push((
                IconName::Chat,
                tr("In board’s chat"),
                StandaloneChatTarget::BoardChat,
            ));
        }
        opts.push((
            IconName::Chat,
            tr("In current chat"),
            StandaloneChatTarget::CurrentChat,
        ));
        opts.push((
            IconName::Plus,
            tr("In new chat"),
            StandaloneChatTarget::NewChat,
        ));
        opts
    }

    pub(in crate::ui::standalone) fn run_ask_target(
        &mut self,
        target: StandaloneChatTarget,
        cx: &mut Context<Self>,
    ) {
        self.ask_menu = None;
        if let Some(id) = self.session.current_id().map(str::to_string) {
            cx.emit(StandaloneEvent::AskAgent {
                id,
                target,
                prompt: None,
            });
        }
        cx.notify();
    }

    fn ensure_snapshot(&mut self, dark_theme: bool, cx: &mut Context<Self>) {
        let Some(board) = self.session.current() else {
            return;
        };
        let Some(key) = board.snapshot_key.clone() else {
            return;
        };
        let tag = (key.clone(), dark_theme);
        if self.snapshot_tag.as_ref() == Some(&tag) {
            return;
        }
        self.snapshot_tag = Some(tag.clone());
        let Some(loader) = self.loader.clone() else {
            return;
        };
        let request = SnapshotRequest {
            board_id: board.id.clone(),
            snapshot_key: key,
            dark_theme,
        };
        self._load_task = Some(cx.spawn(async move |this, cx| {
            let decoded = cx
                .background_executor()
                .spawn(async move {
                    let payload = loader.load(&request)?;
                    decode_snapshot_bytes(&payload.bytes, &payload.media_type, STANDALONE_MAX_SIDE)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.snapshot_tag.as_ref() != Some(&tag) {
                    if let Some(img) = decoded {
                        cx.drop_image(img, None);
                    }
                    return;
                }
                if let Some(decoded) = decoded {
                    this.drop_owned_snapshot(cx);
                    this.snapshot = Some(decoded);
                    this.snapshot_owned = true;
                    cx.notify();
                }
            });
        }));
    }

    pub(in crate::ui::standalone) fn report_stage_bounds(&mut self, cx: &mut Context<Self>) {
        if self.motion.is_closing() {
            return;
        }
        let bounds = self.page_bounds.get();
        let width = f32::from(bounds.size.width);
        let height = f32::from(bounds.size.height);
        if width <= 1. || height <= 1. {
            return;
        }
        let next = StandalonePageBounds {
            x: f32::from(bounds.origin.x),
            y: f32::from(bounds.origin.y),
            width,
            height,
            phone_frame: self.session.is_phone_layout(),
            visible: (cfg!(windows) || self.ask_menu.is_none()) && !self.motion.is_animating(),
        };
        if let Some(changed) = self.session.record_bounds(next) {
            cx.emit(StandaloneEvent::PageBoundsChanged(changed));
        }
    }

    fn on_back(&mut self, _: &Back, _: &mut Window, cx: &mut Context<Self>) {
        if self.ask_menu.take().is_some() {
            return cx.notify();
        }
        if self.bar_mode != StandaloneBarMode::Normal {
            self.bar_mode = StandaloneBarMode::Normal;
            return cx.notify();
        }
        self.emit_back(cx);
    }

    fn on_menu_step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some((pos, idx)) = self.ask_menu else {
            return;
        };
        let len = self.ask_menu_options().len();
        if len == 0 {
            return;
        }
        let next = if forward {
            (idx + 1) % len
        } else {
            (idx + len - 1) % len
        };
        self.ask_menu = Some((pos, next));
        cx.notify();
    }

    fn on_menu_confirm(&mut self, _: &MenuConfirm, _: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, idx)) = self.ask_menu {
            let options = self.ask_menu_options();
            if let Some((_, _, target)) = options.get(idx) {
                self.run_ask_target(*target, cx);
            }
            return;
        }
        match &self.bar_mode {
            StandaloneBarMode::RefreshConfirm => {
                let target = self.session.default_refresh_target();
                self.confirm_refresh(target, cx);
            }
            StandaloneBarMode::PageAsk { shown_at, .. } => {
                if page_ask_enter_allowed(*shown_at, Instant::now()) {
                    let target = self.session.default_refresh_target();
                    self.confirm_page_ask(target, cx);
                }
            }
            StandaloneBarMode::Normal => {}
        }
    }
}

impl Render for StandaloneBoard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark_theme = Theme::global(cx).appearance == Appearance::Dark;
        let (opening_finished, closing_finished) = self.motion.begin_frame(window);
        if closing_finished {
            let weak = cx.weak_entity();
            cx.defer(move |cx| {
                weak.update(cx, |_, cx| cx.emit(StandaloneEvent::CloseFinished))
                    .ok();
            });
        }
        if !self.motion.is_closing() {
            self.ensure_snapshot(dark_theme, cx);
            if opening_finished {
                let weak = cx.weak_entity();
                cx.defer(move |cx| {
                    weak.update(cx, |this, cx| this.report_stage_bounds(cx))
                        .ok();
                });
            }
            self.report_stage_bounds(cx);
        }

        let ui = Theme::ui(cx);
        let chrome = self.motion.chrome_opacity();
        let bar_y = self.motion.bar_offset_y();
        let animating = self.motion.is_animating();
        let card_flight = self.motion.is_card_flight();
        let fallback_scale = self.motion.fallback_scale();
        let backdrop = 1. - (1. - chrome).powi(2);
        let root_bg = if animating {
            UiColors::tint(ui.editor, backdrop)
        } else {
            ui.editor
        };

        let network_bar = (!animating)
            .then(|| self.render_network_strip(window, ui, cx))
            .flatten();

        div()
            .id("board-standalone")
            .key_context("BoardStandalone")
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .bg(root_bg)
            .text_color(ui.foreground)
            .font_family(flux_base::theme::ui_font())
            .overflow_hidden()
            .when_some(fallback_scale, |root, scale| {
                root.opacity(chrome).transform_scale(scale)
            })
            .on_action(cx.listener(Self::on_back))
            .on_action(cx.listener(|this, _: &PrevBoard, window, cx| {
                this.step_neighbor(-1, window, cx);
            }))
            .on_action(cx.listener(|this, _: &NextBoard, window, cx| {
                this.step_neighbor(1, window, cx);
            }))
            .on_action(cx.listener(|this, _: &FirstBoard, window, cx| {
                this.jump_neighbor(0, window, cx);
            }))
            .on_action(cx.listener(|this, _: &LastBoard, window, cx| {
                let last = this.session.len().saturating_sub(1);
                this.jump_neighbor(last, window, cx);
            }))
            .on_action(cx.listener(|this, _: &RequestRefresh, _, cx| {
                this.open_refresh_confirm(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleBar, _, cx| {
                this.quiet_bar = !this.quiet_bar;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &MenuUp, _, cx| this.on_menu_step(false, cx)))
            .on_action(cx.listener(|this, _: &MenuDown, _, cx| this.on_menu_step(true, cx)))
            .on_action(cx.listener(Self::on_menu_confirm))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex_none()
                            .w_full()
                            .when(card_flight, |bar| {
                                bar.opacity(chrome).transform_translate(px(0.), px(bar_y))
                            })
                            .child(self.render_bar(window, cx)),
                    )
                    .children(network_bar)
                    .child(self.render_stage(window, cx)),
            )
            .children(self.render_transition_overlay(ui))
            .when(!cfg!(windows) && !animating, |board| {
                board.children(self.render_ask_menu(cx))
            })
    }
}

pub(in crate::ui::standalone) fn page_ask_enter_allowed(shown_at: Instant, now: Instant) -> bool {
    now.saturating_duration_since(shown_at) >= PAGE_ASK_ENTER_COOLDOWN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_ask_blocks_immediate_enter_and_allows_after_cooldown() {
        let shown = Instant::now();
        assert!(!page_ask_enter_allowed(shown, shown));
        assert!(!page_ask_enter_allowed(
            shown,
            shown + Duration::from_millis(250)
        ));
        assert!(page_ask_enter_allowed(
            shown,
            shown + PAGE_ASK_ENTER_COOLDOWN
        ));
    }
}
