//! What the window tells the empty editor and the start page.

use std::rc::Rc;

use gpui::{App, SharedString, Window};

/// Starts a new file in the project's tree.
pub type NewFile = Rc<dyn Fn(&mut Window, &mut App)>;

/// What the window knows about itself, for the empty editor.
pub struct StartScreen<'a> {
    /// Window message: file-opening errors, "Project: ~/…".
    pub notice: Option<&'a SharedString>,
    /// Files from the command line are still being read, so the screen is not shown.
    pub loading: bool,
    /// A project without files: there is nothing to open, a file can be made ([`NewFile`]).
    pub new_file: Option<NewFile>,
}
