//! The guide's action with a field: a tour slide's live task. The guide's other actions and their
//! keys live with the guide (`ui/guide.rs`).

use gpui::Action;

use crate::welcome::ui::guide::Tour;

/// A tour slide's live task: its keys were pressed in the guide (bound in the guide's own key
/// context, [`CONTEXT`], by [`tour::bind_keys`]).
///
/// [`CONTEXT`]: crate::welcome::ui::guide::CONTEXT
/// [`tour::bind_keys`]: crate::welcome::ui::tour::bind_keys
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = welcome, no_json)]
pub struct TryTask(pub Tour);
