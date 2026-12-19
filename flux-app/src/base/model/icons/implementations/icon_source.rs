use gpui::SharedString;

use crate::base::model::icons::IconSource;

impl IconSource {
    /// The path gpui asks [`Assets`](crate::base::model::icons::structs::assets::Assets) for.
    pub fn path(&self) -> SharedString {
        match self {
            IconSource::Builtin(name) => name.path().into(),
            IconSource::Asset(path) => path.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::model::icons::{IconName, builtin_folder_icon};
    use crate::base::theme::Theme;

    /// Directory icons are filled; the open one differs from the closed one.
    #[test]
    fn folders_open_and_closed() {
        let ui = Theme::flux_night().ui;
        assert_eq!(
            builtin_folder_icon(false, &ui).source,
            IconSource::Builtin(IconName::Folder)
        );
        assert_eq!(
            builtin_folder_icon(true, &ui).source,
            IconSource::Builtin(IconName::FolderOpen)
        );
        assert_eq!(builtin_folder_icon(true, &ui).color, ui.folder);
    }
}
