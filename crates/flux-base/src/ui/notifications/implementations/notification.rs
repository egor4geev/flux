use gpui::{Action, SharedString};

use crate::notification_center::NotificationGroup;
use crate::ui::notifications::{Notification, NotificationKind, Progress};

impl Notification {
    pub fn new(kind: NotificationKind, title: impl Into<SharedString>) -> Self {
        Self {
            kind,
            title: title.into(),
            body: None,
            actions: Vec::new(),
            sticky: kind == NotificationKind::Error,
            quiet: false,
            group: NotificationGroup::General,
            progress: None,
        }
    }

    pub fn info(title: impl Into<SharedString>) -> Self {
        Self::new(NotificationKind::Info, title)
    }

    pub fn success(title: impl Into<SharedString>) -> Self {
        Self::new(NotificationKind::Success, title)
    }

    pub fn warning(title: impl Into<SharedString>) -> Self {
        Self::new(NotificationKind::Warning, title)
    }

    pub fn error(title: impl Into<SharedString>) -> Self {
        Self::new(NotificationKind::Error, title)
    }

    /// A line or two under the title (plain text; it wraps).
    pub fn body(mut self, body: impl Into<SharedString>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// A link at the bottom of the card: dispatches `action` and closes the card.
    pub fn action(mut self, label: impl Into<SharedString>, action: impl Action) -> Self {
        self.actions.push((label.into(), Box::new(action)));
        self
    }

    pub fn group(mut self, group: NotificationGroup) -> Self {
        self.group = group;
        self
    }

    #[allow(dead_code)] // The plugin API (stage 8) and the progress of background tasks use it.
    /// A task in progress (see [`Progress`]).
    pub fn progress(mut self, progress: Progress) -> Self {
        self.progress = Some(progress);
        self
    }

    /// Goes away by itself.
    pub fn transient(mut self) -> Self {
        self.sticky = false;
        self
    }

    /// Recorded without a card: the window says it itself.
    pub fn quiet(mut self) -> Self {
        self.quiet = true;
        self
    }

    /// Whether one of the card's links runs an action named so ("git::ResolveConflicts").
    pub fn offers(&self, names: &[&str]) -> bool {
        self.actions
            .iter()
            .any(|(_, action)| names.contains(&action.name()))
    }
}

impl Clone for Notification {
    fn clone(&self) -> Self {
        Self {
            kind: self.kind,
            title: self.title.clone(),
            body: self.body.clone(),
            actions: self
                .actions
                .iter()
                .map(|(label, action)| (label.clone(), action.boxed_clone()))
                .collect(),
            sticky: self.sticky,
            quiet: self.quiet,
            group: self.group.clone(),
            progress: self.progress,
        }
    }
}

impl std::fmt::Debug for Notification {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Notification")
            .field("kind", &self.kind)
            .field("title", &self.title)
            .field("body", &self.body)
            .field("group", &self.group)
            .field("progress", &self.progress)
            .field(
                "actions",
                &self
                    .actions
                    .iter()
                    .map(|(label, action)| (label, action.name()))
                    .collect::<Vec<_>>(),
            )
            .finish()
    }
}
