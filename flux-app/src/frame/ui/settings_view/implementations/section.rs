use gpui::SharedString;

use crate::frame::model::settings_view::Section;

impl Section {
    /// A stable key: the ids of the page's elements.
    pub(in crate::frame::ui::settings_view) fn key(&self) -> SharedString {
        match self {
            Section::Appearance => "appearance".into(),
            Section::Landscape => "landscape".into(),
            Section::Interface => "interface".into(),
            Section::FileIcons => "file-icons".into(),
            Section::Panels => "panels".into(),
            Section::System => "system".into(),
            Section::Language => "language".into(),
            Section::Notifications => "notifications".into(),
            Section::Agents => "agents".into(),
            Section::Agent(id) => format!("agent-{id}").into(),
            Section::Editor => "editor".into(),
            Section::LanguageServers => "language-servers".into(),
            Section::VersionControl => "version-control".into(),
            Section::Plugins => "plugins".into(),
            Section::Plugin(id) => format!("plugin-{id}").into(),
            Section::Updates => "updates".into(),
            Section::About => "about".into(),
            Section::Memory => "memory".into(),
            Section::Diagnostics => "diagnostics".into(),
        }
    }
}
