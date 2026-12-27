use gpui::WeakEntity;

use crate::search::model::file_finder::{BoardSearch, FileQuery};
use crate::search::ui::file_finder::ProjectFiles;
use crate::workspace::Workspace;

pub struct FileFinder {
    pub(in crate::search::ui::file_finder) project: Option<ProjectFiles>,
    pub(in crate::search::ui::file_finder) boards: BoardSearch,
    pub(in crate::search::ui::file_finder) workspace: WeakEntity<Workspace>,
    pub(in crate::search::ui::file_finder) query: FileQuery,
}
