use gpui::Entity;

use crate::agents::chat::ClaudeChat;
use crate::editor::Editor;
use crate::editor::diff_view::DiffView;
use crate::editor::merge_view::MergeView;
use crate::git::log::GitLogView;
use crate::media::image_view::ImageView;
use crate::plugins::ToolKey;
use crate::plugins::view::PluginView;
use crate::terminal::TerminalGroup;

/// What a tab shows: a document, a terminal tab brought over from the panel, a diff, or the merge
/// tool of a conflicted file.
#[derive(Clone, PartialEq)]
pub(in crate::workspace) enum TabItem {
    Editor(Entity<Editor>),
    Terminal(Entity<TerminalGroup>),
    Diff(Entity<DiffView>),
    Merge(Entity<MergeView>),
    /// A tab of the Git window (the log, a history) brought over from it.
    Log(Entity<GitLogView>),
    /// A Claude session's chat (part «Пульт Claude»: chats live only in tabs).
    Claude(Entity<ClaudeChat>),
    /// A picture: an image file, or Claude's picture from a chat (part 10.2).
    Image(Entity<ImageView>),
    /// A plugin's window that lives among the editor's tabs (`location = "editor"`, API 0.3): a
    /// board, a preview. It stays here — no island to move it to.
    Plugin(ToolKey, Entity<PluginView>),
}
