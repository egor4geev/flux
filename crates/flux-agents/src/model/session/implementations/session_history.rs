use crate::api::SessionEvent;
use crate::model::session::{AfterRead, AgentSession, History, HistoryState};
use crate::services::chat_taint;
use crate::services::session::load_session;
use flux_agent::AgentError;
use gpui::{AppContext, Context};

impl History {
    pub(in crate::model::session) fn new(state: HistoryState) -> Self {
        Self {
            state,
            report: None,
            loads: 0,
            start: false,
            inputs: Vec::new(),
            waiters: Vec::new(),
        }
    }

    /// On disk → reading: whether a read starts now.
    pub(in crate::model::session) fn begin_read(&mut self) -> bool {
        let begin = self.state == HistoryState::OnDisk;
        if begin {
            self.state = HistoryState::Reading;
        }
        begin
    }

    /// The read ended (well or not): in memory; what waited for it is handed back.
    pub(in crate::model::session) fn finish_read(&mut self) -> AfterRead {
        self.state = HistoryState::InMemory;
        self.loads += 1;
        AfterRead {
            start: std::mem::take(&mut self.start),
            inputs: std::mem::take(&mut self.inputs),
            waiters: std::mem::take(&mut self.waiters),
        }
    }

    /// Something waits for the read.
    pub(in crate::model::session) fn has_waiting(&self) -> bool {
        self.start || !self.inputs.is_empty()
    }
}

impl AgentSession {
    pub(crate) fn progress_report(&self) -> Option<&crate::model::progress::ProgressOverride> {
        self.history.report.as_ref()
    }

    pub(crate) fn save_progress(
        &mut self,
        data: Option<&crate::model::progress::ProgressOverride>,
        cx: &gpui::App,
    ) {
        if !self.keeps_chat_boards() {
            return;
        }
        self.history.report = data
            .filter(|d| d.steps.as_ref().is_some_and(|s| !s.is_empty()))
            .map(|d| crate::model::progress::ProgressOverride {
                title: d.title.clone(),
                steps: d.steps.clone(),
                kind: d.kind,
                text: d.text.clone(),
                ..Default::default()
            });
        self.persist_progress(cx);
    }

    pub(in crate::model::session) fn persist_progress(&self, cx: &gpui::App) {
        if let Some(id) = self.cli_id()
            && crate::services::chat_progress::queue(
                &self.options.cwd,
                self.agent_id().as_str(),
                id,
                self.history.report.as_ref(),
            )
        {
            cx.background_executor()
                .spawn(async { crate::services::chat_progress::flush() })
                .detach();
        }
    }

    /// The conversation `id` stays unread: the chat goes on without it.
    pub(in crate::model::session) fn could_not_read(
        &mut self,
        id: &str,
        error: &AgentError,
        cx: &mut Context<Self>,
    ) {
        self.history_failed = true;
        self.nothing_saved = matches!(error, AgentError::NoConversation(_));
        eprintln!(
            "flux: can't read {} session {id}: {error}",
            self.factory.descriptor().name
        );
        cx.emit(SessionEvent::Changed);
        cx.notify();
    }

    /// Reads the saved conversation when it is only on disk (a restored chat coming into sight,
    /// a message to it, a remote call that needs it); nothing when it is in memory or being read.
    pub fn ensure_loaded(&mut self, cx: &mut Context<Self>) {
        if !self.history.begin_read() {
            return;
        }
        self.drawn.set(false);
        let factory = self.factory.clone();
        let cwd = self.options.cwd.clone();
        let settings = self.options.settings.clone();
        let session_id = self.cli_id().unwrap_or_default().to_string();
        let parent = self.parent_session_id().map(str::to_owned);
        let restore = self.history.loads == 0 && self.keeps_chat_boards();
        let agent = self.agent_id().clone();
        let read = cx.background_spawn(async move {
            let board = if restore {
                crate::services::chat_boards::load(&cwd, agent.as_str(), &session_id)
            } else {
                None
            };
            (
                restore
                    .then(|| {
                        crate::services::chat_progress::load(&cwd, agent.as_str(), &session_id)
                    })
                    .flatten(),
                chat_taint::load(&cwd, agent.as_str(), &session_id),
                load_session(factory, settings, cwd, session_id, parent),
                board,
            )
        });
        #[cfg(feature = "scenario")]
        let since = std::time::Instant::now();
        self._load = Some(cx.spawn(async move |this, cx| {
            let (report, source, loaded, board) = read.await;
            this.update(cx, |this, cx| {
                if report.is_some() && this.history.report.is_none() && this.keeps_chat_boards() {
                    this.history.report = report;
                    cx.notify();
                }
                if let Some(board) = board
                    && !this.board.has_boards()
                    && this.keeps_chat_boards()
                {
                    this.board = board;
                    cx.notify();
                }
                if let Some(source) = source {
                    this.note_foreign_text(source, cx);
                }
                this.loaded(loaded, cx);
                #[cfg(feature = "scenario")]
                eprintln!(
                    "flux: scenario: chat {} read in {} ms ({} entries)",
                    this.cli_id().unwrap_or_default(),
                    since.elapsed().as_millis(),
                    this.model.entries.len()
                );
            })
            .ok();
        }));
        cx.emit(SessionEvent::Changed);
        cx.notify();
    }
}
