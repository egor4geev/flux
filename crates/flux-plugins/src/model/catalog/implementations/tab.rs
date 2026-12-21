use crate::i18n::tr;
use crate::model::catalog::Tab;

impl Tab {
    pub(crate) const ALL: [Tab; 3] = [Tab::Overview, Tab::Permissions, Tab::Contributions];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Tab::Overview => tr("Overview"),
            Tab::Permissions => tr("Permissions"),
            Tab::Contributions => tr("Contributions"),
        }
    }
}
