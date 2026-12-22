use crate::i18n::tr;
use crate::model::manager::Tab;

impl Tab {
    pub(crate) const ALL: [Tab; 4] = [
        Tab::Overview,
        Tab::Permissions,
        Tab::Contributions,
        Tab::Log,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Tab::Overview => tr("Overview"),
            Tab::Permissions => tr("Permissions"),
            Tab::Contributions => tr("Contributions"),
            Tab::Log => tr("Log"),
        }
    }
}
