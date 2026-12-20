use gpui::SharedString;

use crate::frame::model::settings_view::Section;

/// Finds the selected sidebar row before layout, including the pages added by plugins.
pub(in crate::frame) fn sidebar_row(
    selected: &Section,
    appearance: &[Section],
    built_in: &[Section],
    plugin_pages: &[SharedString],
) -> Option<usize> {
    let first_plugin = 1 + appearance.len() + built_in.len();
    appearance
        .iter()
        .position(|section| *section == *selected)
        .map(|index| 1 + index)
        .or_else(|| {
            let index = built_in.iter().position(|section| *section == *selected)?;
            Some(1 + appearance.len() + index)
        })
        .or_else(|| {
            let Section::Plugin(id) = selected else {
                return None;
            };
            let index = plugin_pages.iter().position(|page| page == id)?;
            Some(first_plugin + index)
        })
        .or_else(|| (*selected == Section::About).then(|| first_plugin + plugin_pages.len()))
        .or_else(|| (*selected == Section::Memory).then(|| first_plugin + plugin_pages.len() + 1))
}

/// Parses the requested settings section before a scenario opens the overlay.
#[cfg(any(feature = "scenario", test))]
pub(in crate::frame) fn parse_section(section: String) -> Option<Section> {
    Some(match section.as_str() {
        "theme" => Section::Theme,
        "interface" => Section::Interface,
        "file-icons" => Section::FileIcons,
        "language" => Section::Language,
        "system" => Section::System,
        "updates" => Section::Updates,
        "editor" => Section::Editor,
        "language-servers" => Section::LanguageServers,
        "plugins" => Section::Plugins,
        "notifications" => Section::Notifications,
        "version-control" => Section::VersionControl,
        "claude" | "agents" => Section::Claude,
        "about" => Section::About,
        "memory" => Section::Memory,
        other => Section::Plugin(other.strip_prefix("plugin:")?.to_string().into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_pages_precede_about_and_memory() {
        let pages = ["first".into(), "second".into()];
        let row = |section| sidebar_row(&section, &[Section::Theme], &[Section::Plugins], &pages);
        assert_eq!(row(Section::Theme), Some(1));
        assert_eq!(row(Section::Plugins), Some(2));
        assert_eq!(row(Section::Plugin("second".into())), Some(4));
        assert_eq!(row(Section::Plugin("missing".into())), None);
        assert_eq!(row(Section::About), Some(5));
        assert_eq!(row(Section::Memory), Some(6));
    }

    #[test]
    fn scenarios_accept_agent_aliases_and_plugin_ids() {
        assert_eq!(parse_section("agents".into()), Some(Section::Claude));
        assert_eq!(parse_section("claude".into()), Some(Section::Claude));
        assert_eq!(
            parse_section("plugin:abc".into()),
            Some(Section::Plugin("abc".into()))
        );
        assert_eq!(parse_section("unknown".into()), None);
    }
}
