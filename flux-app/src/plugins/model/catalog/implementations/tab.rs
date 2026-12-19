use crate::i18n::tr;
use crate::plugins::model::catalog::Tab;

impl Tab {
    pub(in crate::plugins) const ALL: [Tab; 3] =
        [Tab::Overview, Tab::Permissions, Tab::Contributions];

    pub(in crate::plugins) fn label(self) -> &'static str {
        match self {
            Tab::Overview => tr("Overview"),
            Tab::Permissions => tr("Permissions"),
            Tab::Contributions => tr("Contributions"),
        }
    }
}
