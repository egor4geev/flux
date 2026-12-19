use crate::base::model::icon_themes::Entry;

/// What a set gives files and folders nothing else matches.
#[derive(Debug, Clone, Default)]
pub(in crate::base::model::icon_themes) struct Defaults {
    pub(in crate::base::model::icon_themes) file: Option<Entry>,
    pub(in crate::base::model::icon_themes) folder: Option<Entry>,
    pub(in crate::base::model::icon_themes) folder_open: Option<Entry>,
}
