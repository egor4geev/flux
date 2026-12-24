use crate::frame::model::settings_view::Group;
use crate::i18n::tr;

impl Group {
    pub(in crate::frame) fn label(self) -> &'static str {
        match self {
            Group::Basics => tr("Basics"),
            Group::Agents => tr("Agents"),
            Group::Coding => tr("Coding"),
            Group::Extensions => tr("Extensions"),
            Group::Flux => "Flux",
        }
    }
}
