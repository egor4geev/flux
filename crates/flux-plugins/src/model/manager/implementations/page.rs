use crate::i18n::tr;
use crate::model::manager::Page;

impl Page {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Page::Marketplace => tr("Marketplace"),
            Page::Installed => tr("Installed"),
        }
    }
}
