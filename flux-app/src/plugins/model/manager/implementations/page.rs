use crate::i18n::tr;
use crate::plugins::model::manager::Page;

impl Page {
    pub(in crate::plugins) fn label(self) -> &'static str {
        match self {
            Page::Marketplace => tr("Marketplace"),
            Page::Installed => tr("Installed"),
        }
    }
}
