use crate::agents::{chat::AgentChat, session::AgentSession};
use crate::workspace::{Workspace, library::PageAccess};
use flux_board::{
    AccessDecision, BoardAccess, BoardNetworkAction, BoardNetworkView, BoardPermissionScope,
    BoardPermissionsStore, NetworkGrantSummary, NetworkIssue, PREVIEW_ID, PendingNetworkRequest,
    Placement, redact_url_for_display,
};
use flux_web::{Command, NativePage};
use gpui::{App, Context, Entity};
use std::time::{Duration, Instant};

/// Short anti-clickjacking guard before Allow buttons accept a click after auto-opening.
const ALLOW_COOLDOWN: Duration = Duration::from_millis(450);

fn reply(page: &NativePage, id: u32, body: Option<&str>) {
    let _ = page.send(Command::FetchResult { id, body });
}

impl PageAccess {
    /// Initializes network access for a mounted non-preview page, loading matching persisted grants
    /// and pruning any stale grants if the board's HTML changed.
    pub(in crate::workspace) fn for_board(scope: Option<BoardPermissionScope>, html: &str) -> Self {
        let scope = scope.filter(BoardPermissionScope::is_allowed);
        let (scope_key, grants) = match &scope {
            Some(scope) => (
                scope.scope_key(),
                BoardPermissionsStore::open_default().load_for(scope, html),
            ),
            None => (String::new(), Vec::new()),
        };
        Self {
            scope,
            html: html.to_owned(),
            gate: BoardAccess::for_document(scope_key, html, grants),
            request: None,
            in_flight: false,
            panel_open: false,
            shown: None,
            last_issue: None,
            allow_timer: None,
        }
    }

    /// True while a request is awaiting user decision or running on the background thread.
    pub(in crate::workspace) fn is_busy(&self) -> bool {
        self.gate.pending().is_some() || self.in_flight || self.request.is_some()
    }

    /// Projects current network access state into the secret-safe UI view rendered inside the board.
    pub(in crate::workspace) fn view(&self, board_id: Option<String>) -> BoardNetworkView {
        let allow_ready = self
            .shown
            .is_some_and(|shown| shown.elapsed() >= ALLOW_COOLDOWN);
        let pending = self.gate.pending().and_then(|(token, url)| {
            let (host, safe_url, has_hidden_query) = redact_url_for_display(url)?;
            Some(PendingNetworkRequest {
                token,
                host,
                safe_url,
                full_url: url.to_owned(),
                has_hidden_query,
                allow_ready,
            })
        });
        let grants = self
            .gate
            .grants()
            .iter()
            .map(|grant| NetworkGrantSummary {
                id: grant.id.clone(),
                host: grant.host.clone(),
                safe_label: grant.safe_label.clone(),
            })
            .collect();
        BoardNetworkView {
            board_id,
            pending,
            in_flight: self.in_flight,
            grants,
            last_issue: self.last_issue,
            panel_open: self.panel_open,
        }
    }
}

impl Workspace {
    pub(in crate::workspace) fn chat_board_scope(
        &self,
        session: &Entity<AgentSession>,
        board_id: &str,
        cx: &App,
    ) -> Option<BoardPermissionScope> {
        if board_id == PREVIEW_ID {
            return None;
        }
        let root = self.root()?;
        let chat = session.read(cx);
        let sid = chat.cli_id()?;
        let scope = BoardPermissionScope::Chat {
            project: root.to_string_lossy().into_owned(),
            agent_id: chat.agent_id().as_str().into(),
            session_id: sid.into(),
            board_id: board_id.into(),
        };
        scope.is_allowed().then_some(scope)
    }

    pub(in crate::workspace) fn reconcile_network(&mut self, cx: &mut Context<Self>) {
        let Some(live) = self.live_board.as_mut() else {
            return;
        };
        let Some(session) = live.session.upgrade() else {
            self.close_board(cx);
            return;
        };
        let deck = session.read(cx).board_deck();
        if deck
            .current()
            .is_none_or(|b| b.id() != live.id || b.document().html() != live.document.html())
        {
            self.close_board(cx);
        } else if matches!(deck.placement(), Placement::Hidden | Placement::Thumbnail) {
            if live.access.gate.pending().is_none() {
                live.access.panel_open = false;
            }
            live.access.shown = None;
        } else if live.access.gate.pending().is_some() && live.access.shown.is_none() {
            live.access.panel_open = true;
            live.access.shown = Some(Instant::now());
            self.arm_allow_timer(cx);
        }
    }

    fn network_mut(&mut self) -> Option<(&mut PageAccess, &NativePage)> {
        if self.library.open() {
            return self.library.page.as_mut().map(|p| (&mut p.access, &p.page));
        }
        self.live_board.as_mut().map(|p| (&mut p.access, &p.page))
    }

    pub(in crate::workspace) fn sync_network_views(&mut self, cx: &mut Context<Self>) {
        if self.library.open() {
            let view = self
                .library
                .page
                .as_ref()
                .map(|p| p.access.view(None))
                .unwrap_or_default();
            if let Some(solo) = self.library.standalone.clone() {
                solo.update(cx, |v, cx| v.set_network_view(view, cx));
            }
            return;
        }
        if let Some(live) = &self.live_board
            && let Some(chat) = live.chat.upgrade()
        {
            let view = live.access.view(Some(live.id.clone()));
            chat.update(cx, |chat, cx| chat.set_board_network(view, cx));
        }
    }

    pub(in crate::workspace) fn sync_chat_network(
        &self,
        chat: &Entity<AgentChat>,
        cx: &mut Context<Self>,
    ) {
        let view = self
            .live_board
            .as_ref()
            .filter(|live| live.chat.upgrade().as_ref() == Some(chat))
            .map(|live| live.access.view(Some(live.id.clone())))
            .unwrap_or_default();
        chat.update(cx, |chat, cx| chat.set_board_network(view, cx));
    }

    pub(in crate::workspace) fn request_network(
        &mut self,
        id: u32,
        url: String,
        cx: &mut Context<Self>,
    ) {
        let Some((state, page)) = self.network_mut() else {
            return;
        };
        if state.request.is_some() {
            state.last_issue = Some(NetworkIssue::BusyOrLimit);
            reply(page, id, None);
            self.sync_network_views(cx);
            cx.notify();
            return;
        }
        let allowed = state.gate.permits(&url);
        let Some((token, _)) = state.gate.request(&url) else {
            state.last_issue = Some(NetworkIssue::InvalidUrl);
            reply(page, id, None);
            self.sync_network_views(cx);
            cx.notify();
            return;
        };
        state.last_issue = None;
        state.request = Some((token, id));
        if allowed {
            self.answer_network(token, AccessDecision::Once, cx);
        } else {
            state.panel_open = true;
            state.shown = Some(Instant::now());
            self.arm_allow_timer(cx);
            self.sync_network_views(cx);
            cx.notify();
        }
    }

    pub(in crate::workspace) fn record_network_blocked(
        &mut self,
        reason: &str,
        cx: &mut Context<Self>,
    ) {
        let issue = match reason {
            "policy" => NetworkIssue::PolicyBlocked,
            "busy" | "limit" => NetworkIssue::BusyOrLimit,
            "invalid" => NetworkIssue::InvalidUrl,
            _ => return,
        };
        let Some((state, _)) = self.network_mut() else {
            return;
        };
        state.last_issue = Some(issue);
        self.sync_network_views(cx);
        cx.notify();
    }

    pub(in crate::workspace) fn handle_network_action(
        &mut self,
        action: BoardNetworkAction,
        cx: &mut Context<Self>,
    ) {
        match action {
            BoardNetworkAction::Decide { token, decision } => {
                self.answer_network(token, decision, cx);
            }
            BoardNetworkAction::Revoke { grant_id } => {
                self.revoke_network_grant(&grant_id, cx);
            }
            BoardNetworkAction::TogglePanel => {
                if let Some((state, _)) = self.network_mut()
                    && state.gate.pending().is_none()
                {
                    state.panel_open = !state.panel_open;
                    self.sync_network_views(cx);
                    cx.notify();
                }
            }
            BoardNetworkAction::ClosePanel => {
                if let Some((state, _)) = self.network_mut()
                    && state.gate.pending().is_none()
                {
                    state.panel_open = false;
                    self.sync_network_views(cx);
                    cx.notify();
                }
            }
        }
    }

    fn arm_allow_timer(&mut self, cx: &mut Context<Self>) {
        let task = cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(ALLOW_COOLDOWN + Duration::from_millis(20))
                .await;
            let _ = weak.update(cx, |ws, cx| {
                ws.sync_network_views(cx);
                cx.notify();
            });
        });
        if let Some((state, _)) = self.network_mut() {
            state.allow_timer = Some(task);
        }
    }

    fn revoke_network_grant(&mut self, grant_id: &str, cx: &mut Context<Self>) {
        let Some((state, page)) = self.network_mut() else {
            return;
        };
        let scope = state.scope.clone();
        if !state.gate.revoke_by_id(grant_id) {
            return;
        }
        if let Some(scope) = scope {
            BoardPermissionsStore::open_default().revoke(&scope, grant_id);
        }
        if state.gate.pending().is_none()
            && !state.in_flight
            && let Some((_, id)) = state.request.take()
        {
            reply(page, id, None);
        }
        self.sync_network_views(cx);
        cx.notify();
    }

    fn answer_network(&mut self, token: u64, choice: AccessDecision, cx: &mut Context<Self>) {
        let Some((state, page)) = self.network_mut() else {
            return;
        };
        let Some((key, id)) = state.request else {
            return;
        };
        if key != token || state.gate.pending().map(|p| p.0) != Some(token) {
            return;
        }
        let already_permitted = state
            .gate
            .pending()
            .is_some_and(|(_, url)| state.gate.permits(url));
        if !already_permitted
            && choice != AccessDecision::Deny
            && state.shown.is_none_or(|t| t.elapsed() < ALLOW_COOLDOWN)
        {
            return;
        }
        state.panel_open = false;
        state.shown = None;
        state.allow_timer = None;
        let (approved, new_grant) = state.gate.authorize(token, choice);
        if let (Some(grant), Some(scope)) = (new_grant, state.scope.clone()) {
            let html = state.html.clone();
            BoardPermissionsStore::open_default().add(&scope, &html, grant);
        }
        let Some(get) = approved else {
            state.request = None;
            state.in_flight = false;
            reply(page, id, None);
            self.refresh_network_snapshot(cx);
            self.sync_network_views(cx);
            cx.notify();
            return;
        };
        state.in_flight = true;
        self.sync_network_views(cx);
        cx.notify();
        let task = cx.background_executor().spawn(async move { get.read() });
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |ws, cx| {
                if let Some((state, page)) = ws.network_mut()
                    && state.request == Some((token, id))
                {
                    state.request = None;
                    state.in_flight = false;
                    if result.is_none() {
                        state.last_issue = Some(NetworkIssue::FetchFailed);
                    }
                    reply(page, id, result.as_deref());
                    ws.refresh_network_snapshot(cx);
                    ws.sync_network_views(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}
