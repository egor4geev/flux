use crate::frame::settings_view::Section;
use crate::welcome::ui::whats_new::Way;

impl Way {
    /// A page of Settings by the name the notes call it, with the place on it after `#`.
    pub(in crate::welcome::ui::whats_new) fn to_settings(name: &str) -> Option<Self> {
        let (page, place) = match name.split_once('#') {
            Some((page, place)) => (page, Some(place.to_string())),
            None => (name, None),
        };
        let section = match page {
            "appearance" => Section::Appearance,
            "landscape" => Section::Landscape,
            "interface" => Section::Interface,
            "panels" => Section::Panels,
            "system" => Section::System,
            "agents" => Section::Agents,
            "boards" => Section::Boards,
            "plugins" => Section::Plugins,
            _ => return None,
        };
        Some(Self::Settings(section, place))
    }
}
