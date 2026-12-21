use gpui::SharedString;

use crate::base::icons::IconName;
use crate::frame::appearance_settings::Page;
use crate::frame::model::settings_view::Section;
use crate::i18n::tr;

impl Section {
    /// The pages of Appearance, listed under it.
    pub(in crate::frame::ui::settings_view) const APPEARANCE: [Section; 4] = [
        Section::Theme,
        Section::Interface,
        Section::FileIcons,
        Section::Language,
    ];

    /// The sections above the plugins' pages; About goes after them.
    pub(in crate::frame::ui::settings_view) const BUILT_IN: [Section; 8] = [
        Section::System,
        Section::Updates,
        Section::Editor,
        Section::LanguageServers,
        Section::VersionControl,
        Section::Notifications,
        Section::Agents,
        Section::Plugins,
    ];

    pub(in crate::frame::ui::settings_view) fn label(&self) -> &'static str {
        match self {
            Section::Theme => tr("Theme"),
            Section::Interface => tr("Interface"),
            Section::FileIcons => tr("File Icons"),
            Section::Language => tr("Language"),
            Section::System => tr("System Settings"),
            Section::Updates => tr("Updates"),
            Section::Editor => tr("Editor"),
            Section::LanguageServers => tr("Language Servers"),
            Section::VersionControl => tr("Version Control"),
            Section::Notifications => tr("Notifications"),
            Section::Plugins | Section::Plugin(_) => tr("Plugins"),
            Section::Agents => tr("Agents"),
            Section::About => tr("About"),
            Section::Memory => tr("Memory"),
        }
    }

    pub(in crate::frame::ui::settings_view) fn icon(&self) -> IconName {
        match self {
            Section::Theme | Section::Interface | Section::FileIcons | Section::Language => {
                IconName::Palette
            }
            Section::System => IconName::Settings,
            Section::Updates => IconName::Update,
            Section::Editor => IconName::Pencil,
            Section::LanguageServers => IconName::Command,
            Section::VersionControl => IconName::Branch,
            Section::Notifications => IconName::Bell,
            Section::Plugins | Section::Plugin(_) => IconName::Puzzle,
            Section::Agents => IconName::Agents,
            Section::About => IconName::Info,
            Section::Memory => IconName::Gauge,
        }
    }

    /// The page of Appearance this section shows.
    pub(in crate::frame::ui::settings_view) fn appearance_page(&self) -> Option<Page> {
        match self {
            Section::Theme => Some(Page::Theme),
            Section::Interface => Some(Page::Interface),
            Section::FileIcons => Some(Page::FileIcons),
            Section::Language => Some(Page::Language),
            _ => None,
        }
    }

    /// A stable key: the element ids of the sidebar.
    pub(in crate::frame::ui::settings_view) fn key(&self) -> SharedString {
        match self {
            Section::Theme => "theme".into(),
            Section::Interface => "interface".into(),
            Section::FileIcons => "file-icons".into(),
            Section::Language => "language".into(),
            Section::System => "system".into(),
            Section::Updates => "updates".into(),
            Section::Editor => "editor".into(),
            Section::LanguageServers => "language-servers".into(),
            Section::VersionControl => "version-control".into(),
            Section::Notifications => "notifications".into(),
            Section::Plugins => "plugins".into(),
            Section::Plugin(id) => format!("plugin-{id}").into(),
            Section::Agents => "claude".into(),
            Section::About => "about".into(),
            Section::Memory => "memory".into(),
        }
    }
}
