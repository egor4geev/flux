use crate::git::branch_dialogs::Done;

/// The plugin's wait for a flow: `git-done` goes to it when the flow ends — or, should the flow
/// end without a word, with that said.
pub(in crate::workspace::plugin_git) struct Waiting {
    pub(in crate::workspace::plugin_git) done: Done,
}
