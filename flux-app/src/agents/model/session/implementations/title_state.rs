use crate::agents::model::session::{ReadyTitleAction, RenameAction, TitleState};

impl TitleState {
    pub(in crate::agents::model::session) fn with_custom(title: String) -> Self {
        Self {
            custom: Some(title),
            pending_native: None,
        }
    }

    pub(in crate::agents::model::session) fn custom_title(&self) -> Option<&str> {
        self.custom.as_deref()
    }

    pub(in crate::agents::model::session) fn set_custom(&mut self, title: String) {
        self.pending_native = None;
        self.custom = Some(title);
    }

    pub(in crate::agents::model::session) fn plan_rename(
        &mut self,
        raw: &str,
        native_rename: bool,
        has_connection: bool,
        is_draft: bool,
        cli_id: Option<&str>,
    ) -> RenameAction {
        let title = raw.trim().to_string();
        if title.is_empty() {
            return RenameAction::Ignore;
        }
        if native_rename {
            if has_connection {
                self.pending_native = None;
                return RenameAction::SendNative(title);
            }
            self.pending_native = Some(title.clone());
            return RenameAction::QueueNative {
                title,
                start_backend: !is_draft && cli_id.is_some(),
            };
        }
        self.custom = Some(title.clone());
        self.pending_native = None;
        RenameAction::ApplyCustom {
            title,
            persist_id: cli_id.map(str::to_string),
        }
    }

    pub(in crate::agents::model::session) fn should_ignore_agent_title(
        &self,
        native_rename: bool,
    ) -> bool {
        if native_rename {
            self.pending_native.is_some()
        } else {
            self.custom.is_some()
        }
    }

    pub(in crate::agents::model::session) fn on_ready(
        &mut self,
        native_rename: bool,
        session_id: Option<&str>,
    ) -> ReadyTitleAction {
        if let Some(title) = self.pending_native.take() {
            return ReadyTitleAction::SendNative(title);
        }
        if !native_rename && let (Some(id), Some(title)) = (session_id, self.custom.clone()) {
            return ReadyTitleAction::PersistCustom {
                id: id.to_string(),
                title,
            };
        }
        ReadyTitleAction::None
    }

    pub(in crate::agents::model::session) fn switch_agent(
        &mut self,
        next_native_rename: bool,
    ) -> Option<String> {
        let kept = self.custom.take().or_else(|| self.pending_native.take())?;
        if next_native_rename {
            self.pending_native = Some(kept.clone());
        } else {
            self.custom = Some(kept.clone());
        }
        Some(kept)
    }
}
