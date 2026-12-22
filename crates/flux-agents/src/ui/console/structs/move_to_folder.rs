use gpui::Action;

/// Moves the selected level-1 session into `Some(folder_id)` or back to root (`None`).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = claude_console, no_json)]
pub(in crate::ui::console) struct MoveToFolder(pub(in crate::ui::console) Option<String>);
