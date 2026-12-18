use crate::i18n::tr;
use crate::plugins::ui::manager::Page;

impl Page {
    pub(in crate::plugins::ui::manager) fn label(self) -> &'static str {
        match self {
            Page::Marketplace => tr("Marketplace"),
            Page::Installed => tr("Installed"),
        }
    }
}
