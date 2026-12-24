use crate::frame::model::settings_view::{Group, Section};

/// The row of the page `selected` in the sidebar, where every group begins with a row for its name.
/// `pages` — all of them, in the sidebar's order.
pub(in crate::frame) fn sidebar_row(
    selected: &Section,
    pages: &[(Group, Section)],
) -> Option<usize> {
    let page = pages.iter().position(|(_, section)| section == selected)?;
    let mut last = None;
    let headings = pages[..=page]
        .iter()
        .filter(|(group, _)| last.replace(*group) != Some(*group))
        .count();
    Some(page + headings)
}

/// Parses the requested page before a scenario opens Settings.
#[cfg(any(feature = "scenario", test))]
pub(in crate::frame) fn parse_section(section: String) -> Option<Section> {
    Some(match section.as_str() {
        "appearance" | "theme" => Section::Appearance,
        "landscape" => Section::Landscape,
        "interface" => Section::Interface,
        "file-icons" => Section::FileIcons,
        "panels" => Section::Panels,
        "system" => Section::System,
        "language" => Section::Language,
        "notifications" => Section::Notifications,
        "agents" | "claude" => Section::Agents,
        "editor" => Section::Editor,
        "language-servers" => Section::LanguageServers,
        "version-control" => Section::VersionControl,
        "plugins" => Section::Plugins,
        "updates" => Section::Updates,
        "about" => Section::About,
        "memory" => Section::Memory,
        "diagnostics" => Section::Diagnostics,
        other => match other.split_once(':')? {
            ("agent", id) => Section::Agent(id.to_string().into()),
            ("plugin", id) => Section::Plugin(id.to_string().into()),
            _ => return None,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_of_the_groups_take_rows_of_their_own() {
        let pages = [
            (Group::Basics, Section::Appearance),
            (Group::Basics, Section::System),
            (Group::Extensions, Section::Plugins),
            (Group::Extensions, Section::Plugin("todo".into())),
            (Group::Flux, Section::About),
        ];
        let row = |section| sidebar_row(&section, &pages);
        assert_eq!(row(Section::Appearance), Some(1));
        assert_eq!(row(Section::System), Some(2));
        assert_eq!(row(Section::Plugins), Some(4));
        assert_eq!(row(Section::Plugin("todo".into())), Some(5));
        assert_eq!(row(Section::Plugin("gone".into())), None);
        assert_eq!(row(Section::About), Some(7));
    }

    #[test]
    fn scenarios_name_pages_of_agents_and_plugins_by_id() {
        let parsed = |name: &str| parse_section(name.to_string());
        assert_eq!(parsed("theme"), Some(Section::Appearance));
        assert_eq!(parsed("claude"), Some(Section::Agents));
        assert_eq!(
            parsed("agent:claude"),
            Some(Section::Agent("claude".into()))
        );
        assert_eq!(parsed("plugin:abc"), Some(Section::Plugin("abc".into())));
        assert_eq!(parsed("unknown"), None);
        assert_eq!(parsed("other:abc"), None);
    }
}
