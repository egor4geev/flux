//! The actions of the project with fields, which the window takes.

use std::path::PathBuf;

use gpui::Action;

use crate::project::api::TabArea;

/// Open a file of the tree in an area of tabs; one open elsewhere moves there.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = workspace, no_json)]
pub struct OpenInArea {
    pub path: PathBuf,
    pub area: TabArea,
}
