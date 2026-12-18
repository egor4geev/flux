use crate::i18n::tr;
use crate::plugins::ui::manager::Tab;

impl Tab {
    pub(in crate::plugins::ui::manager) const ALL: [Tab; 4] = [
        Tab::Overview,
        Tab::Permissions,
        Tab::Contributions,
        Tab::Log,
    ];

    pub(in crate::plugins::ui::manager) fn label(self) -> &'static str {
        match self {
            Tab::Overview => tr("Overview"),
            Tab::Permissions => tr("Permissions"),
            Tab::Contributions => tr("Contributions"),
            Tab::Log => tr("Log"),
        }
    }
}
