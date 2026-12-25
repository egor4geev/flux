use crate::workspace::new_project::Waiting;

/// A project just created, on its way into a window: which one is the user's to choose, and a new
/// project may take the very window it was made in. The window that opens it takes it from here, so
/// its first task goes once.
#[derive(Default)]
pub(in crate::workspace) struct Opening(pub(in crate::workspace) Option<Waiting>);
