use gpui::{App, Entity, EntityId, FocusHandle, Focusable, Window};

use crate::agents::chat::AgentChat;
use crate::editor::Editor;
use crate::editor::diff_view::DiffView;
use crate::editor::merge_view::MergeView;
use crate::git::log::GitLogView;
use crate::media::image_view::ImageView;
use crate::plugins::ToolKey;
use crate::terminal::TerminalGroup;
use crate::workspace::tabs::TabItem;
use crate::workspace::{is_modified, owned_editor};

impl TabItem {
    pub(in crate::workspace) fn editor(&self) -> Option<&Entity<Editor>> {
        match self {
            TabItem::Editor(editor) => Some(editor),
            _ => None,
        }
    }

    pub(in crate::workspace) fn terminal(&self) -> Option<&Entity<TerminalGroup>> {
        match self {
            TabItem::Terminal(group) => Some(group),
            _ => None,
        }
    }

    pub(in crate::workspace) fn diff(&self) -> Option<&Entity<DiffView>> {
        match self {
            TabItem::Diff(view) => Some(view),
            _ => None,
        }
    }

    pub(in crate::workspace) fn merge(&self) -> Option<&Entity<MergeView>> {
        match self {
            TabItem::Merge(view) => Some(view),
            _ => None,
        }
    }

    pub(in crate::workspace) fn log(&self) -> Option<&Entity<GitLogView>> {
        match self {
            TabItem::Log(view) => Some(view),
            _ => None,
        }
    }

    pub(in crate::workspace) fn claude(&self) -> Option<&Entity<AgentChat>> {
        match self {
            TabItem::Agent(chat) => Some(chat),
            _ => None,
        }
    }

    pub(in crate::workspace) fn image(&self) -> Option<&Entity<ImageView>> {
        match self {
            TabItem::Image(view) => Some(view),
            _ => None,
        }
    }

    /// A plugin window's tab: its tool window.
    pub(in crate::workspace) fn plugin_tool(&self) -> Option<ToolKey> {
        match self {
            TabItem::Plugin(key, _) => Some(*key),
            _ => None,
        }
    }

    pub(in crate::workspace) fn entity_id(&self) -> EntityId {
        match self {
            TabItem::Editor(editor) => editor.entity_id(),
            TabItem::Terminal(group) => group.entity_id(),
            TabItem::Diff(view) => view.entity_id(),
            TabItem::Merge(view) => view.entity_id(),
            TabItem::Log(view) => view.entity_id(),
            TabItem::Agent(chat) => chat.entity_id(),
            TabItem::Image(view) => view.entity_id(),
            TabItem::Plugin(_, view) => view.entity_id(),
        }
    }

    pub(in crate::workspace::tabs) fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self {
            TabItem::Log(view) => view.focus_handle(cx),
            TabItem::Agent(chat) => chat.focus_handle(cx),
            TabItem::Editor(editor) => editor.focus_handle(cx),
            TabItem::Terminal(group) => group.focus_handle(cx),
            TabItem::Diff(view) => view.focus_handle(cx),
            TabItem::Merge(view) => view.focus_handle(cx),
            TabItem::Image(view) => view.focus_handle(cx),
            TabItem::Plugin(_, view) => view.focus_handle(cx),
        }
    }

    /// The keyboard is in the tab.
    pub(in crate::workspace) fn contains_focused(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle(cx).contains_focused(window, cx)
    }

    /// Unsaved changes: a document's, or those of the working copy a diff opened without a tab.
    pub(in crate::workspace) fn is_modified(&self, cx: &App) -> bool {
        match self {
            TabItem::Editor(editor) => is_modified(editor, cx),
            TabItem::Diff(view) => owned_editor(view, cx).is_some_and(|e| is_modified(&e, cx)),
            TabItem::Merge(view) => view.read(cx).is_modified(cx),
            TabItem::Terminal(_)
            | TabItem::Log(_)
            | TabItem::Agent(_)
            | TabItem::Image(_)
            | TabItem::Plugin(..) => false,
        }
    }
}
