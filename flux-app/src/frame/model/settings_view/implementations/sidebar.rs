#[cfg(any(feature = "scenario", test))]
use crate::frame::model::settings_view::Section;
use crate::frame::model::settings_view::{Group, NavRow};

/// The rows of the sidebar: the pages under the names of their groups. `pages` — the group of each one
/// in order, and whether it is listed (the search leaves only the pages that answer).
pub(in crate::frame) fn nav_rows(
    pages: impl IntoIterator<Item = (Group, bool)>,
    folded: impl Fn(Group) -> bool,
) -> Vec<NavRow> {
    let mut rows = Vec::new();
    let mut last = None;
    for (index, (group, listed)) in pages.into_iter().enumerate() {
        if !listed {
            continue;
        }
        let folded = folded(group);
        if last.replace(group) != Some(group) {
            rows.push(NavRow::Group { group, folded });
        }
        if !folded {
            rows.push(NavRow::Page(index));
        }
    }
    rows
}

/// The page after (`down`) or before the page `from` among the rows; from a hidden one — the first or
/// the last of them.
pub(in crate::frame) fn next_page(rows: &[NavRow], from: usize, down: bool) -> Option<usize> {
    let pages: Vec<usize> = rows
        .iter()
        .filter_map(|row| match row {
            NavRow::Page(page) => Some(*page),
            NavRow::Group { .. } => None,
        })
        .collect();
    if down {
        pages.iter().copied().find(|page| *page > from)
    } else {
        pages.iter().rev().copied().find(|page| *page < from)
    }
}

/// Parses the requested page before a scenario opens Settings.
#[cfg(any(feature = "scenario", test))]
pub(in crate::frame) fn parse_section(section: String) -> Option<Section> {
    Some(match section.as_str() {
        "appearance" | "theme" => Section::Appearance,
        "landscape" => Section::Landscape,
        "interface" | "file-icons" => Section::Interface,
        "panels" => Section::Panels,
        "system" | "language" => Section::System,
        "notifications" => Section::Notifications,
        "agents" | "claude" => Section::Agents,
        "boards" => Section::Boards,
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

    const PAGES: [(Group, bool); 5] = [
        (Group::Basics, true),
        (Group::Basics, true),
        (Group::Extensions, true),
        (Group::Extensions, true),
        (Group::Flux, true),
    ];

    fn name(group: Group, folded: bool) -> NavRow {
        NavRow::Group { group, folded }
    }

    #[test]
    fn the_pages_stand_under_their_groups_and_a_folded_group_hides_them() {
        use NavRow::Page;
        assert_eq!(
            nav_rows(PAGES, |group| group == Group::Extensions),
            [
                name(Group::Basics, false),
                Page(0),
                Page(1),
                name(Group::Extensions, true),
                name(Group::Flux, false),
                Page(4),
            ]
        );
        // The search: a group without answers is not named.
        let mut found = PAGES;
        found[0].1 = false;
        found[1].1 = false;
        found[2].1 = false;
        assert_eq!(
            nav_rows(found, |_| false),
            [
                name(Group::Extensions, false),
                Page(3),
                name(Group::Flux, false),
                Page(4),
            ]
        );
    }

    #[test]
    fn the_arrows_go_past_what_is_folded() {
        let rows = nav_rows(PAGES, |group| group == Group::Extensions);
        assert_eq!(next_page(&rows, 0, true), Some(1));
        assert_eq!(next_page(&rows, 1, true), Some(4));
        assert_eq!(next_page(&rows, 4, true), None);
        assert_eq!(next_page(&rows, 4, false), Some(1));
        assert_eq!(next_page(&rows, 0, false), None);
        // The open page is in the folded group.
        assert_eq!(next_page(&rows, 2, true), Some(4));
        assert_eq!(next_page(&rows, 2, false), Some(1));
    }

    #[test]
    fn scenarios_name_pages_of_agents_and_plugins_by_id() {
        let parsed = |name: &str| parse_section(name.to_string());
        assert_eq!(parsed("theme"), Some(Section::Appearance));
        assert_eq!(parsed("claude"), Some(Section::Agents));
        // The file icons have no page of their own any more.
        assert_eq!(parsed("file-icons"), Some(Section::Interface));
        // The language is on the page of the system.
        assert_eq!(parsed("language"), Some(Section::System));
        assert_eq!(
            parsed("agent:claude"),
            Some(Section::Agent("claude".into()))
        );
        assert_eq!(parsed("plugin:abc"), Some(Section::Plugin("abc".into())));
        assert_eq!(parsed("unknown"), None);
        assert_eq!(parsed("other:abc"), None);
    }
}
