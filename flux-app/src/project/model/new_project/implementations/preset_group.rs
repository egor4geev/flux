use crate::i18n::tr;
use crate::project::model::new_project::PresetGroup;

impl PresetGroup {
    pub(crate) fn label(self) -> &'static str {
        match self {
            PresetGroup::Basic => tr("Basic"),
            PresetGroup::Web => tr("Web"),
            PresetGroup::Services => tr("Backend Services"),
            PresetGroup::Rust => "Rust",
            PresetGroup::Extensions => tr("Extensions"),
        }
    }
}
