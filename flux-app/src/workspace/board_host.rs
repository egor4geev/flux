//! Own the active page in the window, separate from the document kept by each chat.
use super::{Workspace, structs::live_board::LiveBoard};
use crate::agents::{
    chat::AgentChat,
    session::{AgentSession, SessionEvent},
};
use crate::base::theme::{Appearance, Theme};
use flux_agent::ToolOutput;
use flux_board::{BoardHostEvent, BoardNetworkView, BoardPermissionsStore, SurfaceGeometry};
use flux_web::{Command, Event, NativePage, PageNotice};
use gpui::{App, Context, Entity, EntityId, Window};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

impl Workspace {
    pub(super) fn bind_board(&mut self, chat: &Entity<AgentChat>, cx: &mut Context<Self>) {
        let weak = cx.weak_entity();
        let emitter = chat.downgrade();
        let callback = Rc::new(move |event, window: &mut Window, cx: &mut App| {
            let weak = weak.clone();
            let emitter = emitter.clone();
            window.defer(cx, move |win, cx| {
                if let Some(chat) = emitter.upgrade() {
                    weak.update(cx, |s, cx| s.on_board_event(&chat, event, win, cx))
                        .ok();
                }
            });
        });
        chat.update(cx, |chat, _| chat.set_board_host_callback(Some(callback)));
    }

    fn on_board_event(
        &mut self,
        chat: &Entity<AgentChat>,
        event: BoardHostEvent,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let owner = chat.read(cx).session().entity_id();
        match event {
            BoardHostEvent::Inspect { revision, x, y } => {
                self.inspect_spot(chat, revision, x, y, cx);
                return;
            }
            BoardHostEvent::QuestionAnswered { id, choice } => {
                let session = chat.read(cx).session().clone();
                let valid = session
                    .read(cx)
                    .board_deck()
                    .pending_question()
                    .is_some_and(|q| q.id == id && choice < q.choices.len());
                if valid {
                    self.answer_board_question(owner, &id, choice);
                    session.update(cx, |session, cx| {
                        session.resolve_board_question(&id, cx);
                    });
                }
                return;
            }
            BoardHostEvent::SaveRequested {
                board_id,
                title,
                shared,
            } => {
                self.save_page(chat, &board_id, title, shared, cx);
                return;
            }
            BoardHostEvent::BoardRemoved { board_id } => {
                self.on_board_removed(chat, owner, &board_id, cx);
                return;
            }
            BoardHostEvent::PointRequested(point) => {
                let active = self.current_claude_chat(win, cx).as_ref() == Some(chat);
                self.request_board_point(owner, point.board_id, point.selector, active);
                return;
            }
            BoardHostEvent::Network(action) => {
                if self.current_claude_chat(win, cx).as_ref() == Some(chat) {
                    if matches!(
                        action,
                        flux_board::BoardNetworkAction::Decide {
                            decision: flux_board::AccessDecision::Once
                                | flux_board::AccessDecision::Always,
                            ..
                        }
                    ) {
                        flux_base::telemetry::record(
                            flux_base::telemetry::Metric::BoardNetworkAllow,
                        );
                    }
                    self.handle_network_action(action, cx);
                }
                return;
            }
            _ => {}
        }
        if self.current_claude_chat(win, cx).as_ref() != Some(chat) {
            return;
        }
        match event {
            BoardHostEvent::SurfaceChanged(geo) => {
                self.sync_bookmark(chat, cx);
                self.place_page(chat, &geo, win, cx);
            }
            BoardHostEvent::SnapshotRequested { .. } => self.capture_page(),
            _ => {}
        }
    }

    /// The page is beneath gpui. Hide its input before showing a modal, menu, card, or drag.
    pub(super) fn sync_live_board(&mut self, win: &mut Window, cx: &mut Context<Self>) {
        self.prune_board_state(cx);
        let current = if self.library.open() {
            None
        } else {
            self.current_claude_chat(win, cx)
        };
        for (chat, _) in &self.claude_chat_subscriptions {
            if current.as_ref() != Some(chat) && chat.read(cx).is_board_annotating() {
                chat.update(cx, |chat, cx| chat.cancel_board_annotation(cx));
            }
        }
        if self.library.open() {
            self.close_board(cx);
            self.sync_standalone(win, cx);
            return;
        }
        if self.live_board.as_ref().is_some_and(|live| {
            current.as_ref().map(|c| c.read(cx).session().entity_id()) != Some(live.owner)
        }) {
            self.close_board(cx);
        }
        let Some(chat) = current else { return };
        if !chat.read(cx).session().read(cx).board_deck().has_boards() {
            self.close_board(cx);
            return;
        }
        self.reconcile_network(cx);
        self.sync_chat_network(&chat, cx);
        let host_covered = self.workspace_occluded(win, cx);
        chat.update(cx, |c, cx| c.set_board_occluded(host_covered, cx));
        if host_covered || chat.read(cx).has_board_overlay(cx) {
            if let Some(live) = &self.live_board {
                live.page.hide();
            }
            return;
        }
        if let Some(geo) = chat.read(cx).board_surface_geometry() {
            self.place_page(&chat, &geo, win, cx);
        }
    }

    pub(super) fn route_page_input(&self, win: &Window) {
        if self.live_board.is_none() && !self.library.open() {
            return;
        }
        let scale = native_surface_scale(cfg!(windows), win.ui_scale(), win.scale_factor());
        let rects: Vec<_> = win
            .native_surface_overlays()
            .map(|b| {
                [b.origin.x, b.origin.y, b.size.width, b.size.height].map(|v| f32::from(v) * scale)
            })
            .collect();
        if let Some(live) = &self.live_board {
            live.page.set_overlays(&rects);
        }
        self.standalone_overlay(&rects);
    }

    fn workspace_occluded(&self, win: &Window, cx: &App) -> bool {
        self.covered() || self.over_board(win, cx)
    }

    pub(super) fn over_board(&self, win: &Window, cx: &App) -> bool {
        crate::base::dialog::is_open(win)
            || self.modal.is_some()
            || self.leaving_modal.as_ref().is_some_and(|l| !l.done())
            || self.over.is_some()
            || self.leaving_over.as_ref().is_some_and(|l| !l.done())
            || self.project_search.read(cx).is_open()
            || self.tab_menu.is_some()
            || self.journal_open
            || cx.has_active_drag()
    }

    fn request_board_point(
        &mut self,
        owner: EntityId,
        board_id: String,
        selector: String,
        active: bool,
    ) {
        if active
            && let Some(live) = &self.live_board
            && live.owner == owner
            && live.id == board_id
            && live.ready
        {
            self.board_pending_points.remove(&(owner, board_id));
            let _ = live.page.send(Command::Point {
                selector: &selector,
            });
            return;
        }
        queue_pending_point(&mut self.board_pending_points, owner, board_id, selector);
    }

    fn deliver_pending_point(&mut self) {
        let Some(live) = &self.live_board else {
            return;
        };
        if !live.ready {
            return;
        }
        if let Some(selector) =
            take_pending_point(&mut self.board_pending_points, live.owner, &live.id)
        {
            let _ = live.page.send(Command::Point {
                selector: &selector,
            });
        }
    }

    fn on_board_removed(
        &mut self,
        chat: &Entity<AgentChat>,
        owner: EntityId,
        board_id: &str,
        cx: &mut Context<Self>,
    ) {
        self.board_pending_points
            .remove(&(owner, board_id.to_owned()));
        let session = chat.read(cx).session().clone();
        if let Some(scope) = self.chat_board_scope(&session, board_id, cx) {
            BoardPermissionsStore::open_default().forget_scope(&scope);
        }
        let empty = !session.read(cx).board_deck().has_boards();
        if self
            .board_answers
            .get(&owner)
            .is_some_and(|(_, target, _, _, _)| target == board_id || empty)
        {
            self.cancel_board_question(owner, None, cx);
        }
        if self
            .live_board
            .as_ref()
            .is_some_and(|live| live.owner == owner && live.id == board_id)
        {
            self.close_board(cx);
        }
    }

    fn answer_board_question(&mut self, owner: EntityId, id: &str, choice: usize) -> bool {
        if self
            .board_answers
            .get(&owner)
            .is_some_and(|(key, _, _, _, _)| key == id)
            && let Some((_, _, _, tx, _)) = self.board_answers.remove(&owner)
        {
            return tx.send(choice).is_ok();
        }
        false
    }

    fn cancel_board_question(
        &mut self,
        owner: EntityId,
        expected_id: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let matches = self
            .board_answers
            .get(&owner)
            .is_some_and(|(key, _, _, _, _)| expected_id.is_none_or(|id| key == id));
        if !matches {
            return;
        }
        if let Some((id, _, session, tx, _subs)) = self.board_answers.remove(&owner) {
            drop(tx);
            cx.defer(move |cx| {
                let _ = session.update(cx, |s, cx| s.resolve_board_question(&id, cx));
            });
        }
    }

    fn prune_board_state(&mut self, cx: &mut Context<Self>) {
        if self.board_pending_points.is_empty() && self.board_answers.is_empty() {
            return;
        }
        let open_owners: Vec<EntityId> = self
            .claude_chat_subscriptions
            .iter()
            .map(|(chat, _)| chat.read(cx).session().entity_id())
            .collect();
        self.board_pending_points
            .retain(|(owner, _), _| open_owners.contains(owner));
        let stale: Vec<EntityId> = self
            .board_answers
            .iter()
            .filter_map(|(&owner, (id, _, session, tx, _))| {
                let open = open_owners.contains(&owner);
                let alive = session.upgrade().is_some_and(|s| {
                    let s = s.read(cx);
                    !matches!(s.model().status, flux_agent::Status::Exited { .. })
                        && s.board_deck()
                            .pending_question()
                            .is_some_and(|q| q.id == *id)
                });
                (!open || tx.is_canceled() || !alive).then_some(owner)
            })
            .collect();
        for owner in stale {
            self.cancel_board_question(owner, None, cx);
        }
    }

    pub(super) fn close_board(&mut self, cx: &mut Context<Self>) {
        let Some(live) = self.live_board.take() else {
            return;
        };
        self.board_epoch += 1;
        if let Some(chat) = live.chat.upgrade() {
            chat.update(cx, |c, cx| {
                c.set_board_native_cutout(false, cx);
                c.set_board_network(BoardNetworkView::default(), cx);
            });
        }
        if let Some(session) = live.session.upgrade() {
            session.update(cx, |s, cx| {
                s.set_board_ready(&live.id, live.revision, false, cx);
            });
        }
    }

    fn place_page(
        &mut self,
        chat: &Entity<AgentChat>,
        geo: &SurfaceGeometry,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.workspace_occluded(win, cx) || chat.read(cx).has_board_overlay(cx) {
            if let Some(live) = &self.live_board {
                live.page.hide();
            }
            return;
        }
        let session = chat.read(cx).session().clone();
        let Some(board) = session.read(cx).board_deck().current() else {
            self.close_board(cx);
            return;
        };
        if geo.board_id.as_deref() != Some(board.id()) || geo.revision != board.revision() {
            return;
        }
        let failed = board.native_failed();
        if self.live_board.as_ref().is_some_and(|live| {
            live.owner != session.entity_id()
                || live.id != board.id()
                || live.document.html() != board.document().html()
                || live.document.preview() != board.document().preview()
                || (board.document().preview().is_some() && live.revision != board.revision())
        }) {
            self.close_board(cx);
        }
        let Some(rect) = geo.rect.filter(|_| geo.live_wanted) else {
            if let Some(live) = &self.live_board {
                live.page.hide();
            }
            chat.update(cx, |c, cx| c.set_board_native_cutout(false, cx));
            return;
        };
        if self.live_board.is_none() {
            if failed {
                return;
            }
            self.mount_board(chat, win, false, cx);
        }
        let Some(revision_changed) = self.sync_live_document(&session, geo.revision, cx) else {
            if self.live_board.is_some() {
                self.board_notice(PageNotice::Terminated, win, cx);
            }
            return;
        };
        let Some(live) = self.live_board.as_mut() else {
            return;
        };
        let scale = native_surface_scale(cfg!(windows), win.ui_scale(), win.scale_factor());
        let size = [(rect.width * scale).round(), (rect.height * scale).round()];
        let resized = live.capture_size.replace(size) != Some(size);
        live.page.position(
            [rect.x, rect.y, rect.width, rect.height],
            scale,
            geo.corner_radius,
            live.ready,
        );
        let ready = live.ready;
        let id = live.id.clone();
        if ready {
            self.deliver_pending_point();
        }
        chat.update(cx, |c, cx| {
            c.set_board_native_cutout(ready && !cfg!(feature = "scenario"), cx)
        });
        if ready && !geo.page_ready {
            session.update(cx, |s, cx| s.set_board_ready(&id, geo.revision, true, cx));
        }
        if ready && (revision_changed || resized) {
            self.schedule_capture(win, cx);
        }
    }

    /// Pushes updated data and theme to the mounted page. Returns `None` if no page is mounted or
    /// sending updated data fails.
    fn sync_live_document(
        &mut self,
        session: &Entity<AgentSession>,
        revision: u64,
        cx: &App,
    ) -> Option<bool> {
        let dark = Theme::get(cx).appearance == Appearance::Dark;
        let palette = page_palette(cx);
        let live = self.live_board.as_mut()?;
        let revision_changed = live.revision != revision;
        if revision_changed
            && let Some(document) = session
                .read(cx)
                .board_deck()
                .current()
                .map(|b| b.document().clone())
        {
            live.page
                .send(Command::Data {
                    data: document.data(),
                })
                .ok()?;
            live.document = document;
            live.revision = revision;
        }
        let theme_changed = dark != live.dark || palette != live.palette;
        if theme_changed {
            live.palette = palette;
            live.dark = dark;
            let _ = live.page.send(Command::Theme {
                dark,
                colors: &page_colors(palette),
            });
        }
        Some(revision_changed || theme_changed)
    }

    fn mount_board(
        &mut self,
        chat: &Entity<AgentChat>,
        win: &mut Window,
        retried: bool,
        cx: &mut Context<Self>,
    ) {
        let session = chat.read(cx).session().clone();
        let Some(board) = session.read(cx).board_deck().current() else {
            return;
        };
        let doc = board.document().clone();
        let id = board.id().to_owned();
        let revision = board.revision();
        let Ok((page, rx)) = NativePage::open(win, &doc) else {
            session.update(cx, |s, cx| s.fail_board_page(&id, revision, cx));
            return;
        };
        self.board_epoch += 1;
        let epoch = self.board_epoch;
        let dark = Theme::get(cx).appearance == Appearance::Dark;
        let palette = page_palette(cx);
        let _ = page.send(Command::Theme {
            dark,
            colors: &page_colors(palette),
        });
        let scope = if doc.preview().is_some() {
            None
        } else {
            self.chat_board_scope(&session, &id, cx)
        };
        let access = crate::workspace::library::PageAccess::for_board(scope, cx);
        self.live_board = Some(LiveBoard {
            diagnostics: Default::default(),
            inspection_id: 0,
            inspection: None,
            access,
            owner: session.entity_id(),
            session: session.downgrade(),
            chat: chat.downgrade(),
            id,
            revision,
            document: doc,
            page,
            ready: false,
            dark,
            retried,
            palette,
            capture_size: None,
            capture_timer: None,
            capture_again: false,
            snapshot_revision: None,
        });
        self.sync_network_views(cx);
        cx.spawn_in(win, async move |workspace, cx| {
            while let Ok(event) = rx.recv().await {
                let active = workspace.update_in(cx, |workspace, win, cx| {
                    if workspace.board_epoch != epoch {
                        return false;
                    }
                    workspace.board_notice(event, win, cx);
                    true
                });
                if !matches!(active, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
        cx.spawn_in(win, async move |workspace, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(12))
                .await;
            workspace
                .update_in(cx, |workspace, win, cx| {
                    if workspace.board_epoch == epoch
                        && workspace
                            .live_board
                            .as_ref()
                            .is_some_and(|b| !b.ready && !b.access.is_busy())
                    {
                        workspace.board_notice(PageNotice::Terminated, win, cx);
                    }
                })
                .ok();
        })
        .detach();
    }

    fn board_notice(&mut self, event: PageNotice, win: &mut Window, cx: &mut Context<Self>) {
        let Some(live) = self.live_board.as_mut() else {
            return;
        };
        let Some(chat) = live.chat.upgrade() else {
            self.close_board(cx);
            return;
        };
        let session = chat.read(cx).session().clone();
        let id = live.id.clone();
        let revision = live.revision;
        match event {
            PageNotice::Inspection { id, payload } => {
                if id == live.inspection_id
                    && let Some(tx) = live.inspection.take()
                {
                    let _ = tx.send(payload);
                }
            }
            PageNotice::Diagnostic(line) => live.record_diagnostic(line),
            PageNotice::Resource { id, path } => {
                let Some(target) = live.document.preview().cloned() else {
                    live.page.respond(id, None);
                    return;
                };
                let epoch = self.board_epoch;
                let label: String = path
                    .split('?')
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .take(200)
                    .collect();
                let read = cx
                    .background_executor()
                    .spawn(async move { target.read_resource(&path) });
                cx.spawn(async move |weak, cx| {
                    let result = read.await;
                    let _ = weak.update(cx, |workspace, _| {
                        if workspace.board_epoch == epoch
                            && let Some(live) = workspace.live_board.as_mut()
                        {
                            let status = result.as_ref().map_or(502, |r| r.status);
                            if status >= 400 {
                                live.record_diagnostic(format!("HTTP {status} {label}"));
                            }
                            live.page.respond(id, result.as_ref());
                        }
                    });
                })
                .detach();
            }
            PageNotice::Fetch { id, url } => match live.document.preview() {
                None => self.request_network(id, url, cx),
                // The page asks its own server; without an answer it would wait for ever.
                Some(_) => drop(live.page.send(Command::FetchResult { id, body: None })),
            },
            PageNotice::FetchBlocked(reason) => {
                if live.document.preview().is_none() {
                    self.record_network_blocked(&reason, cx);
                }
            }
            PageNotice::Ready => {
                live.ready = true;
                self.deliver_pending_point();
                session.update(cx, |s, cx| s.set_board_ready(&id, revision, true, cx));
                self.schedule_capture(win, cx);
                cx.notify();
            }
            PageNotice::SnapshotFailed => {
                live.snapshot_revision = None;
                if std::mem::take(&mut live.capture_again) {
                    self.schedule_capture(win, cx);
                }
            }
            PageNotice::Snapshot(bytes) => {
                if let Some(rev) = live.snapshot_revision.take() {
                    session.update(cx, |s, cx| s.set_board_snapshot(&id, rev, bytes, cx));
                }
                if std::mem::take(&mut live.capture_again) {
                    self.schedule_capture(win, cx);
                }
            }
            PageNotice::Error(message) => session.update(cx, |s, cx| {
                s.apply_board_event(&id, revision, Event::Error { message }, cx)
            }),
            PageNotice::Terminated => {
                let retry = !live.retried;
                self.handle_board_terminated(&chat, &session, &id, revision, retry, win, cx);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_board_terminated(
        &mut self,
        chat: &Entity<AgentChat>,
        session: &Entity<AgentSession>,
        id: &str,
        revision: u64,
        retry: bool,
        win: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if retry {
            flux_base::telemetry::record_crash(flux_base::telemetry::ErrorReason::WebviewCrash);
        }
        self.close_board(cx);
        if retry {
            self.mount_board(chat, win, true, cx);
        } else {
            session.update(cx, |s, cx| s.fail_board_page(id, revision, cx));
        }
        cx.notify();
    }

    fn schedule_capture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let epoch = self.board_epoch;
        let Some(live) = &mut self.live_board else {
            return;
        };
        // Cancel the previous timer while the splitter is moving.
        live.capture_timer = Some(cx.spawn_in(window, async move |ws, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(300))
                .await;
            ws.update(cx, |ws, _| {
                if ws.board_epoch == epoch {
                    ws.capture_page()
                }
            })
            .ok();
        }));
    }

    pub(super) fn refresh_network_snapshot(&mut self, cx: &mut Context<Self>) {
        if self.library.open() {
            self.schedule_standalone_capture(cx);
            return;
        }
        let Some(live) = &mut self.live_board else {
            return;
        };
        let epoch = self.board_epoch;
        live.capture_timer = Some(cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(350))
                .await;
            weak.update(cx, |workspace, _| {
                if workspace.board_epoch == epoch {
                    workspace.capture_page()
                }
            })
            .ok();
        }));
    }

    fn capture_page(&mut self) {
        if let Some(live) = &mut self.live_board
            && live.ready
        {
            if live.snapshot_revision.is_some() {
                live.capture_again = true;
                return;
            }
            live.snapshot_revision = Some(live.revision);
            live.page.snapshot();
        }
    }

    /// Only a native Flux control can satisfy this request. A page message cannot complete it.
    pub(super) fn board_question(
        &mut self,
        session: &Entity<AgentSession>,
        board: &str,
        question: String,
        choices: Vec<String>,
        cx: &mut Context<Self>,
    ) -> Result<gpui::Task<ToolOutput>, String> {
        self.prune_board_state(cx);
        let owner = session.entity_id();
        if self.board_answers.contains_key(&owner) {
            return Err("A board question is already pending.".into());
        }
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let id = format!(
            "board-{}",
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        );
        session.update(cx, |s, cx| {
            s.ask_on_board(
                id.clone(),
                question,
                choices.clone(),
                Some(board.into()),
                cx,
            )
        })?;
        let expected = id.clone();
        let mut subs = vec![cx.subscribe(session, move |ws, session, event, cx| {
            let ended = matches!(
                event,
                SessionEvent::Interrupted { .. }
                    | SessionEvent::TurnFinished { .. }
                    | SessionEvent::Exited
            );
            let cleared = session
                .read(cx)
                .board_deck()
                .pending_question()
                .is_none_or(|q| q.id != expected);
            if ended || cleared {
                ws.cancel_board_question(owner, Some(&expected), cx);
            }
        })];
        if let Some(chat) = self
            .claude_chat_subscriptions
            .iter()
            .find_map(|(chat, _)| (chat.read(cx).session() == session).then(|| chat.clone()))
        {
            let expected = id.clone();
            subs.push(cx.observe_release(&chat, move |ws, _, cx| {
                ws.cancel_board_question(owner, Some(&expected), cx);
            }));
        }
        let (tx, rx) = futures::channel::oneshot::channel();
        self.board_answers
            .insert(owner, (id, board.to_owned(), session.downgrade(), tx, subs));
        Ok(cx.spawn(async move |_, _| {
            match rx
                .await
                .ok()
                .and_then(|i| choices.get(i).map(|label| (i, label)))
            {
                Some((i, label)) => ToolOutput::text(
                    serde_json::json!({"source":"From the board","choice":i,"label":label})
                        .to_string(),
                ),
                None => ToolOutput::error("Board question closed."),
            }
        }))
    }
}

/// Converts GPUI layout coordinates (`platform_points / ui_scale`) to the native view's unit:
/// AppKit points on macOS (`ui_scale`), physical pixels on Windows (`scale_factor`, which in GPUI
/// already equals `platform_scale * ui_scale`).
pub(super) fn native_surface_scale(windows: bool, ui_scale: f32, scale_factor: f32) -> f32 {
    if windows { scale_factor } else { ui_scale }
}

fn queue_pending_point<K: Eq + std::hash::Hash>(
    pending: &mut HashMap<(K, String), String>,
    owner: K,
    board_id: String,
    selector: String,
) {
    pending.insert((owner, board_id), selector);
}

fn take_pending_point<K: Eq + std::hash::Hash>(
    pending: &mut HashMap<(K, String), String>,
    owner: K,
    board_id: &str,
) -> Option<String> {
    pending.remove(&(owner, board_id.to_owned()))
}

// Compare actual color tokens so accent edits also reach the page without a reload.
pub(super) fn page_palette(cx: &App) -> [u32; 7] {
    let ui = Theme::ui(cx);
    [
        ui.editor,
        ui.foreground,
        ui.text_muted,
        ui.accent,
        ui.success,
        ui.warning,
        ui.error,
    ]
    .map(|color| u32::from(color.to_rgb()))
}

pub(super) fn page_colors(palette: [u32; 7]) -> serde_json::Value {
    let [background, text, muted, accent, success, warning, error] =
        palette.map(|color| format!("#{:06x}", color >> 8));
    serde_json::json!({
        "--flux-background": background, "--flux-text": text, "--flux-muted": muted,
        "--flux-accent": accent, "--flux-success": success, "--flux-warning": warning,
        "--flux-error": error,
    })
}

impl Workspace {
    pub(super) fn sample_usage(&self, window: &Window, cx: &App) {
        use super::TabItem;
        use flux_base::telemetry::{Metric, activity};
        activity(match self.active_item() {
            _ if self.run.panel.read(cx).contains_focus(window, cx) => Metric::TimeDebugRun,
            _ if self.debug.panel.read(cx).contains_focus(window, cx) => Metric::TimeDebugRun,
            _ if self.flows_open => Metric::TimeFlow,
            _ if self.live_board.is_some() || self.library.open() => Metric::TimeBoard,
            Some(TabItem::Editor(_)) => Metric::TimeEditor,
            Some(TabItem::Agent(_)) => Metric::TimeChat,
            Some(TabItem::Diff(_) | TabItem::Log(_)) => Metric::TimeGit,
            Some(TabItem::Terminal(_)) => Metric::TimeTerminal,
            _ => Metric::TimeOther,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_scale_uses_gpui_scale_factor_without_doubling_ui_scale() {
        let platform_scale = 2.0_f32;
        for ui_scale in [1.0_f32, 1.5, 2.0] {
            let gpui_scale_factor = platform_scale * ui_scale;
            assert_eq!(
                native_surface_scale(true, ui_scale, gpui_scale_factor),
                platform_scale * ui_scale
            );
            assert_eq!(
                native_surface_scale(false, ui_scale, gpui_scale_factor),
                ui_scale
            );
        }
    }

    #[test]
    fn deferred_point_delivers_only_to_matching_owner_and_board() {
        let mut pending = HashMap::new();
        queue_pending_point(&mut pending, 1u64, "tasks".into(), "#count".into());
        queue_pending_point(&mut pending, 2u64, "tasks".into(), "#other".into());

        // Different board in the same chat must not steal the pointer.
        assert_eq!(take_pending_point(&mut pending, 1u64, "notes"), None);
        // Matching chat + board receives it once.
        assert_eq!(
            take_pending_point(&mut pending, 1u64, "tasks").as_deref(),
            Some("#count")
        );
        assert_eq!(take_pending_point(&mut pending, 1u64, "tasks"), None);
        // Other chat keeps its own pending pointer intact.
        assert_eq!(
            take_pending_point(&mut pending, 2u64, "tasks").as_deref(),
            Some("#other")
        );
    }

    #[test]
    fn board_theme_has_only_opaque_css_colors() {
        let colors = super::page_colors([0x1234ab80; 7]);
        assert_eq!(colors["--flux-background"], "#1234ab");
        assert_eq!(colors["--flux-accent"], "#1234ab");
        assert_eq!(colors.as_object().unwrap().len(), 7);
    }
}
