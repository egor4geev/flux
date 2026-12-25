use std::path::PathBuf;

use gpui::Task;

/// The projects the slide offers, read in the background when the guide opens.
#[derive(Default)]
pub struct Finish {
    /// Flux's recent projects first, then the other IDEs' ones not among them.
    pub projects: Vec<PathBuf>,
    pub(in crate::welcome::ui::finish) _load: Option<Task<()>>,
}
