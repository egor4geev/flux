/// Quitting is already in progress: a repeated cmd-q (or Quit in the Dock) while dialogs are open
/// does not start a second review.
#[derive(Default)]
pub(in crate::workspace) struct Quitting(pub(in crate::workspace) bool);
