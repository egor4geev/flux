use crate::frame::ui::appearance_settings::Page;
use crate::i18n::tr;

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::Theme => tr("Theme"),
            Page::Interface => tr("Interface"),
            Page::FileIcons => tr("File Icons"),
            Page::Language => tr("Language"),
        }
    }
}
