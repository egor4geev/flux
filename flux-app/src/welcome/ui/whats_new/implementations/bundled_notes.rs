use crate::base::icons::IconName;
use crate::welcome::ui::whats_new::{Item, Notes, Text, Way};

/// The notes of every version that has them: `assets/whats-new/<version>.toml`.
const NOTES: &[&str] = &[
    include_str!("../../../../../assets/whats-new/0.1.0.toml"),
    include_str!("../../../../../assets/whats-new/0.2.0.toml"),
    include_str!("../../../../../assets/whats-new/0.3.0.toml"),
    include_str!("../../../../../assets/whats-new/0.4.0.toml"),
    include_str!("../../../../../assets/whats-new/0.5.0.toml"),
    include_str!("../../../../../assets/whats-new/0.6.0.toml"),
    include_str!("../../../../../assets/whats-new/0.7.0.toml"),
    include_str!("../../../../../assets/whats-new/0.8.0.toml"),
    include_str!("../../../../../assets/whats-new/0.9.0.toml"),
    include_str!("../../../../../assets/whats-new/0.10.0.toml"),
    include_str!("../../../../../assets/whats-new/0.11.0.toml"),
    include_str!("../../../../../assets/whats-new/0.12.0.toml"),
];

/// Every bundled version's notes; a file that can't be read is left out (and said so in the log).
pub(in crate::welcome::ui::whats_new) fn all_notes() -> Vec<Notes> {
    NOTES
        .iter()
        .filter_map(|text| match parse_notes(text) {
            Ok(notes) => Some(notes),
            Err(error) => {
                log::warn!("what's new: notes can't be read: {error}");
                None
            }
        })
        .collect()
}

/// The notes of the latest version not newer than `running`.
pub(in crate::welcome::ui::whats_new) fn latest_up_to(
    notes: &[Notes],
    running: &str,
) -> Option<Notes> {
    let running = parse_version(running)?;
    notes
        .iter()
        .filter_map(|notes| Some((parse_version(&notes.version)?, notes)))
        .filter(|(version, _)| *version <= running)
        .max_by_key(|(version, _)| *version)
        .map(|(_, notes)| notes.clone())
}

/// The notes of `running`'s minor version (any of its patches up to it): what an update to it
/// shows.
pub(in crate::welcome::ui::whats_new) fn notes_of_minor(
    notes: &[Notes],
    running: &str,
) -> Option<Notes> {
    let (major, minor, _) = parse_version(running)?;
    latest_up_to(notes, running).filter(|notes| {
        parse_version(&notes.version).is_some_and(|(a, b, _)| (a, b) == (major, minor))
    })
}

/// "0.2.3" → (0, 2, 3); a pre-release or build suffix ("0.2.0-beta.1") doesn't count: the beta of a
/// version is that version for What's New.
pub(in crate::welcome::ui::whats_new) fn parse_version(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.trim().trim_start_matches('v');
    let core = core.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|part| part.parse::<u64>().ok());
    let major = parts.next()??;
    let minor = parts.next().unwrap_or(Some(0))?;
    let patch = parts.next().unwrap_or(Some(0))?;
    Some((major, minor, patch))
}

/// Where Try It of an item leads: its `action` or its page of `settings`.
fn way_of(item: &toml::Table) -> Result<Option<Way>, String> {
    let named = |key: &str| item.get(key).and_then(|value| value.as_str());
    if let Some(page) = named("settings") {
        let way = Way::to_settings(page).ok_or_else(|| format!("no page of settings `{page}`"))?;
        return Ok(Some(way));
    }
    Ok(named("action").map(|action| Way::Action(action.to_string())))
}

/// Reads a version's notes file.
fn parse_notes(text: &str) -> Result<Notes, String> {
    let table: toml::Table = text
        .parse()
        .map_err(|err: toml::de::Error| err.message().trim().to_string())?;
    let string = |table: &toml::Table, key: &str| -> Result<String, String> {
        table
            .get(key)
            .and_then(|value| value.as_str())
            .map(str::to_string)
            .ok_or_else(|| format!("`{key}` is missing"))
    };
    let version = string(&table, "version")?;
    if parse_version(&version).is_none() {
        return Err(format!("`{version}` isn't a version"));
    }
    let date = string(&table, "date")?;
    let items = table
        .get("items")
        .and_then(|items| items.as_array())
        .ok_or("`[[items]]` are missing")?
        .iter()
        .map(|item| {
            let item = item.as_table().ok_or("an item isn't a table")?;
            let icon_name = string(item, "icon")?;
            let icon = IconName::from_file_name(&icon_name)
                .ok_or_else(|| format!("no icon `{icon_name}`"))?;
            let ru = item.get("ru").and_then(|ru| ru.as_table());
            let translated = |key: &str| ru.and_then(|ru| string(ru, key).ok());
            Ok(Item {
                icon,
                color: string(item, "color")?,
                title: Text {
                    en: string(item, "title")?,
                    ru: translated("title"),
                },
                text: Text {
                    en: string(item, "text")?,
                    ru: translated("text"),
                },
                way: way_of(item)?,
            })
        })
        .collect::<Result<Vec<Item>, String>>()?;
    Ok(Notes {
        version,
        date,
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::settings_view::Section;
    use crate::i18n::Lang;
    use crate::welcome::ui::whats_new::date_label;

    #[test]
    fn bundled_notes_read_in_both_languages() {
        let notes = all_notes();
        assert_eq!(notes.len(), NOTES.len(), "every bundled notes file reads");
        for notes in &notes {
            assert!(parse_version(&notes.version).is_some());
            assert!(
                !date_label(&notes.date).contains('-'),
                "a real date: {}",
                notes.date
            );
            assert!(
                (3..=14).contains(&notes.items.len()),
                "3 to 14 items: {}",
                notes.version
            );
            for item in &notes.items {
                for text in [&item.title, &item.text] {
                    assert!(!text.get(Lang::En).is_empty());
                    assert!(text.ru.is_some(), "a Russian text for {:?}", text.en);
                    assert_ne!(text.get(Lang::Ru), text.get(Lang::En));
                }
            }
        }
        // The running version's notes are there (Help → What's New never comes up empty).
        assert!(Notes::current().is_some());
    }

    /// A card doesn't offer what isn't in Flux any more.
    #[test]
    fn every_try_it_of_this_version_leads_somewhere() {
        let known: Vec<&str> = gpui::generate_list_of_all_registered_actions()
            .map(|action| action.name)
            .collect();
        for item in &Notes::current().unwrap().items {
            if let Some(Way::Action(name)) = &item.way {
                assert!(known.contains(&name.as_str()), "no action `{name}`");
            }
        }
    }

    #[test]
    fn notes_are_parsed_and_picked_by_version() {
        let file = |version: &str| {
            format!(
                "version = \"{version}\"\ndate = \"2026-11-02\"\n\n[[items]]\nicon = \"sparkle\"\n\
                 color = \"violet\"\ntitle = \"T\"\ntext = \"X\"\nru.title = \"Т\"\n\n\
                 [[items]]\nicon = \"claude\"\ncolor = \"claude\"\n\
                 action = \"claude::ToggleClaude\"\ntitle = \"C\"\ntext = \"Y\"\n"
            )
        };
        let notes = parse_notes(&file("0.2.0")).unwrap();
        assert_eq!(notes.items.len(), 2);
        assert_eq!(notes.items[0].icon, IconName::Sparkle);
        assert_eq!(notes.items[0].title.get(Lang::Ru), "Т");
        // No Russian — English.
        assert_eq!(notes.items[0].text.get(Lang::Ru), "X");
        assert_eq!(notes.items[0].way, None);
        let chat = Way::Action("claude::ToggleClaude".to_string());
        assert_eq!(notes.items[1].way, Some(chat));
        let page = file("0.2.0").replace(
            "action = \"claude::ToggleClaude\"",
            "settings = \"agents#a.b\"",
        );
        let page = parse_notes(&page).unwrap().items.remove(1).way;
        assert_eq!(
            page,
            Some(Way::Settings(Section::Agents, Some("a.b".to_string())))
        );
        assert!(
            parse_notes(
                &file("0.2.0").replace("action = \"claude::ToggleClaude\"", "settings = \"none\"")
            )
            .is_err()
        );
        assert_eq!(notes.short_version(), "0.2");
        assert!(parse_notes("version = \"0.2.0\"").is_err());
        assert!(parse_notes(&file("0.2.0").replace("sparkle", "no-such-icon")).is_err());

        let all = vec![
            parse_notes(&file("0.1.0")).unwrap(),
            parse_notes(&file("0.2.0")).unwrap(),
            parse_notes(&file("0.4.0")).unwrap(),
        ];
        let version = |notes: Option<Notes>| notes.map(|notes| notes.version);
        assert_eq!(
            version(latest_up_to(&all, "0.2.5")).as_deref(),
            Some("0.2.0")
        );
        assert_eq!(
            version(latest_up_to(&all, "0.3.0")).as_deref(),
            Some("0.2.0")
        );
        assert_eq!(version(latest_up_to(&all, "0.0.9")), None);
        // An update shows only its own minor's notes.
        assert_eq!(
            version(notes_of_minor(&all, "0.2.1")).as_deref(),
            Some("0.2.0")
        );
        assert_eq!(version(notes_of_minor(&all, "0.3.0")), None);
    }
}
