use crate::agents::{chat::AgentChat, session::AgentSession};
use crate::workspace::{Workspace, library::PageAccess};
use flux_board::{
    AccessDecision, ApprovedGet, BoardAccess, BoardNetworkAction, BoardNetworkView,
    BoardPermissionScope, BoardPermissionsStore, NetworkIssue, PREVIEW_ID, PendingNetworkRequest,
    Placement, RequestStep, SharedSites, redact_url_for_display,
};
use flux_web::{Command, NativePage};
use gpui::{App, Context, Entity};
use std::time::{Duration, Instant};

/// A question that has just come by itself or changed its words takes no answer for this long: the
/// click was meant for what was there before, the question about another site too.
const ALLOW_COOLDOWN: Duration = Duration::from_millis(450);

fn reply(page: &NativePage, id: u32, body: Option<&str>) {
    let _ = page.send(Command::FetchResult { id, body });
}

/// The user took the site away from a board: one saved board can be open in several windows.
fn forget_site(scope: &BoardPermissionScope, site: &str, cx: &mut App) {
    for window in cx.windows() {
        if let Some(window) = window.downcast::<Workspace>() {
            window
                .update(cx, |workspace, _, cx| {
                    workspace.forget_site(scope, site, cx)
                })
                .ok();
        }
    }
}

impl PageAccess {
    /// Network access of a mounted non-preview page, with the sites always allowed for its board and
    /// for every board.
    pub(in crate::workspace) fn for_board(scope: Option<BoardPermissionScope>, cx: &App) -> Self {
        let scope = scope.filter(BoardPermissionScope::is_allowed);
        let sites = scope
            .as_ref()
            .map(|scope| BoardPermissionsStore::open_default().load_for(scope))
            .unwrap_or_default();
        Self {
            scope,
            access: BoardAccess::new(sites, SharedSites::in_force(cx)),
            ..Self::default()
        }
    }

    /// A page of the board `scope` doesn't open `site` without a question any more. Whether this one
    /// is of that board and did.
    fn forget(&mut self, scope: &BoardPermissionScope, site: &str) -> bool {
        self.scope.as_ref() == Some(scope) && self.access.revoke(site)
    }

    /// True while a request is awaiting user decision or running on the background thread.
    pub(in crate::workspace) fn is_busy(&self) -> bool {
        self.queue.question().is_some() || self.queue.is_loading()
    }

    /// A load went well: what failed before it is no news. While the list of sites is open the reason
    /// stays, else it would come and go and move the buttons under the pointer.
    fn went_well(&mut self) {
        if !self.panel_open {
            self.last_issue = None;
        }
    }

    /// The question has its answer: its window goes.
    fn question_is_over(&mut self) {
        self.panel_open = false;
        self.shown = None;
        self.allow_timer = None;
    }

    /// Projects current network access state into the secret-safe UI view rendered inside the board.
    pub(in crate::workspace) fn view(&self, board_id: Option<String>) -> BoardNetworkView {
        let allow_ready = self
            .shown
            .is_some_and(|shown| shown.elapsed() >= ALLOW_COOLDOWN);
        let pending = self.queue.question().and_then(|(token, url)| {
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
        BoardNetworkView {
            board_id,
            pending,
            in_flight: self.queue.is_loading(),
            sites: self.access.own_sites(),
            shared_sites: self.access.shared_sites().map(<[String]>::to_vec),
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
            if live.access.queue.question().is_none() {
                live.access.panel_open = false;
            }
            live.access.shown = None;
        } else if live.access.queue.question().is_some() && live.access.shown.is_none() {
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

    /// The common list changed, or the user turned it on or off: a page on screen follows at once.
    pub(in crate::workspace) fn refresh_shared_sites(&mut self, cx: &mut Context<Self>) {
        let shared = SharedSites::in_force(cx);
        let solo = self.library.page.as_mut().map(|page| &mut page.access);
        let live = self.live_board.as_mut().map(|live| &mut live.access);
        let (mut changed, mut reads_anew) = (false, false);
        for state in solo.into_iter().chain(live) {
            let turned = state.access.shared_sites().is_some() != shared.is_some();
            if !state.access.set_shared(shared.clone()) {
                continue;
            }
            changed = true;
            if state.queue.reconsider(&state.access) {
                state.question_is_over();
            } else if turned && state.shown.is_some() {
                // «Always» means something else now: a click meant for the old text doesn't count.
                state.shown = Some(Instant::now());
                reads_anew = true;
            }
        }
        if reads_anew {
            self.arm_allow_timer(cx);
        }
        if changed {
            self.advance_network(cx);
        }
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
        if let Err(issue) = state.queue.push(id, &url) {
            state.last_issue = Some(issue);
            reply(page, id, None);
        }
        self.advance_network(cx);
    }

    /// Starts what the page's queue has next: a question to the user or a load.
    fn advance_network(&mut self, cx: &mut Context<Self>) {
        while let Some((state, page)) = self.network_mut()
            && let Some(step) = state.queue.advance(&state.access, Instant::now())
        {
            match step {
                RequestStep::Refuse(id) => {
                    state.last_issue = Some(NetworkIssue::TooManyRequests);
                    reply(page, id, None);
                }
                RequestStep::Ask => {
                    state.panel_open = true;
                    state.shown = Some(Instant::now());
                    self.arm_allow_timer(cx);
                }
                RequestStep::Load { token, get } => self.load_network(token, get, cx),
            }
        }
        self.sync_network_views(cx);
        cx.notify();
    }

    pub(in crate::workspace) fn record_network_blocked(
        &mut self,
        reason: &str,
        cx: &mut Context<Self>,
    ) {
        let issue = match reason {
            "policy" => NetworkIssue::PolicyBlocked,
            "limit" => NetworkIssue::TooManyRequests,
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
            BoardNetworkAction::Revoke { site } => self.revoke_site(&site, cx),
            BoardNetworkAction::TogglePanel => {
                if let Some((state, _)) = self.network_mut()
                    && state.queue.question().is_none()
                {
                    state.panel_open = !state.panel_open;
                    self.sync_network_views(cx);
                    cx.notify();
                }
            }
            BoardNetworkAction::ClosePanel => {
                if let Some((state, _)) = self.network_mut()
                    && state.queue.question().is_none()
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

    fn revoke_site(&mut self, site: &str, cx: &mut Context<Self>) {
        let Some((state, _)) = self.network_mut() else {
            return;
        };
        let shared = state.access.shared_sites().unwrap_or_default();
        let for_every_board = shared.iter().any(|known| known == site);
        if !state.access.revoke(site) {
            return;
        }
        if for_every_board {
            SharedSites::revoke(site, cx);
        } else if let Some(scope) = state.scope.clone() {
            BoardPermissionsStore::open_default().revoke(&scope, site);
            let site = site.to_owned();
            cx.defer(move |cx| forget_site(&scope, &site, cx));
        }
        self.sync_network_views(cx);
        cx.notify();
    }

    /// The pages of the board in this window don't open the site without a question any more.
    fn forget_site(&mut self, scope: &BoardPermissionScope, site: &str, cx: &mut Context<Self>) {
        let solo = self.library.page.as_mut().map(|page| &mut page.access);
        let live = self.live_board.as_mut().map(|live| &mut live.access);
        let mut found = false;
        for state in solo.into_iter().chain(live) {
            found |= state.forget(scope, site);
        }
        if found {
            self.sync_network_views(cx);
            cx.notify();
        }
    }

    fn answer_network(&mut self, token: u64, choice: AccessDecision, cx: &mut Context<Self>) {
        let Some((state, page)) = self.network_mut() else {
            return;
        };
        if state.shown.is_none_or(|t| t.elapsed() < ALLOW_COOLDOWN) {
            return;
        }
        let Some(answer) = state.queue.answer(token, choice, &mut state.access) else {
            return;
        };
        state.question_is_over();
        if let Some(site) = &answer.new_site {
            if state.access.shared_sites().is_some() {
                SharedSites::allow(site, cx);
            } else if let Some(scope) = &state.scope {
                BoardPermissionsStore::open_default().add(scope, site);
            }
        }
        for id in &answer.refused {
            reply(page, *id, None);
        }
        match answer.approved {
            Some(get) => self.load_network(token, get, cx),
            None => self.refresh_network_snapshot(cx),
        }
        self.advance_network(cx);
    }

    fn load_network(&mut self, token: u64, get: ApprovedGet, cx: &mut Context<Self>) {
        let task = cx.background_executor().spawn(async move { get.read() });
        cx.spawn(async move |weak, cx| {
            let result = task.await;
            let _ = weak.update(cx, |ws, cx| {
                if let Some((state, page)) = ws.network_mut()
                    && let Some(id) = state.queue.finish(token)
                {
                    match result.is_some() {
                        true => state.went_well(),
                        false => state.last_issue = Some(NetworkIssue::FetchFailed),
                    }
                    reply(page, id, result.as_deref());
                    ws.refresh_network_snapshot(cx);
                    ws.advance_network(cx);
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One saved board stands in two windows, another one in a third.
    #[test]
    fn a_site_taken_away_is_closed_for_every_page_of_its_board() {
        const ADDRESS: &str = "https://example.com/data.json";
        let saved = |id: &str| BoardPermissionScope::Saved {
            saved_board_id: id.into(),
        };
        let page = |id: &str| PageAccess {
            scope: Some(saved(id)),
            access: BoardAccess::new(vec!["example.com".into()], None),
            ..PageAccess::default()
        };
        let (mut same, mut other) = (page("a"), page("b"));
        assert!(same.access.permits(ADDRESS));
        assert!(same.forget(&saved("a"), "example.com"));
        assert!(!same.access.permits(ADDRESS));
        assert!(!same.forget(&saved("a"), "example.com"));
        assert!(!other.forget(&saved("a"), "example.com"));
        assert!(other.access.permits(ADDRESS));
        assert!(!PageAccess::default().forget(&saved("a"), "example.com"));
    }
}
