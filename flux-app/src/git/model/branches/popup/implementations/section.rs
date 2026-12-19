use crate::git::model::branches::popup::Section;
use crate::i18n::tr;

impl Section {
    pub(in crate::git::model::branches::popup) fn label(self) -> &'static str {
        match self {
            Section::Recent => tr("Recent"),
            Section::Local => tr("Local"),
            Section::Remote => tr("Remote"),
            Section::Tags => tr("Tags"),
        }
    }

    /// Tags are many and seldom needed: their node starts collapsed, as in JetBrains IDEs.
    pub(in crate::git::model::branches::popup) fn expanded_by_default(self) -> bool {
        self != Section::Tags
    }
}
