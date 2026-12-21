use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::project::popup::head_branch;
use crate::project::recent;
use crate::welcome::ui::finish::Project;

/// How many recent projects the slide offers.
const MAX_SHOWN: usize = 5;

/// The settings folders of the editors whose recent folders are their `storage.json`'s Open Recent
/// menu.
const MENU_EDITORS: [&str; 5] = ["Code", "Code - Insiders", "Cursor", "VSCodium", "Windsurf"];

/// The folders that hold the IDEs whose recent projects are `recentProjects.xml`: one family's
/// folder of IDEs, and another vendor's IDE folders named by version (`<prefix>2025.1`).
const XML_IDE_FAMILY: &str = "JetBrains";

const XML_IDE_VENDOR: (&str, &str) = ("Google", "AndroidStudio");

// --- Recent projects ---

/// Flux's recent projects, then the other IDEs' ones not among them, newest first, with their
/// branches: up to [`MAX_SHOWN`].
pub(in crate::welcome::ui::finish) fn recent_projects() -> Vec<Project> {
    let mut seen = HashSet::new();
    let own = recent::stored().unwrap_or_default();
    let others = other_ides_dir().map_or_else(Vec::new, |dir| other_projects(&dir));
    own.into_iter()
        .chain(others)
        .filter(|path| path.is_dir())
        .filter(|path| {
            seen.insert(
                flux_platform::path_style::canonicalize(path).unwrap_or_else(|_| path.clone()),
            )
        })
        .take(MAX_SHOWN)
        .map(|path| Project {
            branch: head_branch(&path),
            path,
        })
        .collect()
}

/// Where other IDEs keep their settings: `~/Library/Application Support` (Windows: Roaming
/// AppData, Linux: `~/.config`), or `FLUX_OTHER_IDES_DIR`; none in a scenario without it.
fn other_ides_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("FLUX_OTHER_IDES_DIR").filter(|dir| !dir.is_empty()) {
        return Some(dir.into());
    }
    if std::env::var_os("FLUX_SCENARIO").is_some() {
        return None;
    }
    let home = flux_platform::paths::home()?;
    Some(if cfg!(target_os = "macos") {
        home.join("Library/Application Support")
    } else if cfg!(windows) {
        home.join("AppData").join("Roaming")
    } else {
        home.join(".config")
    })
}

/// The recent projects the IDEs under `support` remember, newest first, no repeats.
fn other_projects(support: &Path) -> Vec<PathBuf> {
    let home = flux_platform::paths::home();
    let mut found: Vec<(u64, PathBuf)> = Vec::new();
    for file in xml_lists(support) {
        if let Ok(text) = fs::read_to_string(&file) {
            let when = modified_ms(&file);
            found.extend(read_recent_xml(&text, when, home.as_deref()));
        }
    }
    for editor in MENU_EDITORS {
        let file = support.join(editor).join("User/globalStorage/storage.json");
        if let Ok(text) = fs::read_to_string(&file) {
            found.extend(read_recent_menu(&text, modified_ms(&file)));
        }
    }
    found.sort_by_key(|(when, _)| std::cmp::Reverse(*when));
    let mut seen = HashSet::new();
    found
        .into_iter()
        .map(|(_, path)| path)
        .filter(|path| seen.insert(path.clone()))
        .collect()
}

/// The `recentProjects.xml` files of the IDEs under `support`.
fn xml_lists(support: &Path) -> Vec<PathBuf> {
    let mut ides: Vec<PathBuf> = Vec::new();
    let dirs = |dir: PathBuf| -> Vec<PathBuf> {
        fs::read_dir(dir)
            .map(|entries| {
                entries
                    .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                    .filter(|path| path.is_dir())
                    .collect()
            })
            .unwrap_or_default()
    };
    ides.extend(dirs(support.join(XML_IDE_FAMILY)));
    let (vendor, prefix) = XML_IDE_VENDOR;
    ides.extend(dirs(support.join(vendor)).into_iter().filter(|dir| {
        dir.file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with(prefix))
    }));
    ides.into_iter()
        .map(|ide| ide.join("options/recentProjects.xml"))
        .filter(|file| file.is_file())
        .collect()
}

/// A file's last change, in milliseconds since 1970 (0 when unknown).
fn modified_ms(file: &Path) -> u64 {
    fs::metadata(file)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_millis() as u64)
}

/// The projects of a `recentProjects.xml`, with when they were last used (milliseconds since 1970):
/// its entries' activation (or opening) time; entries without one — and the older plain list of
/// paths — just before `modified` (the file's change), in their order. `$USER_HOME$` is `home`; a
/// path with another macro is skipped.
fn read_recent_xml(text: &str, modified: u64, home: Option<&Path>) -> Vec<(u64, PathBuf)> {
    let mut found = Vec::new();
    let mut untimed = 0;
    let mut rest = text;
    while let Some(at) = rest.find("<entry key=\"") {
        rest = &rest[at + "<entry key=\"".len()..];
        let Some(end) = rest.find('"') else {
            break;
        };
        let key = unescape(&rest[..end]);
        // The entry's own options: up to the next entry (or the end).
        let body_end = rest.find("<entry key=\"").unwrap_or(rest.len());
        let body = &rest[..body_end];
        let time = ["activationTimestamp", "projectOpenTimestamp"]
            .iter()
            .find_map(|name| option_value(body, name)?.parse::<u64>().ok());
        if let Some(path) = expand(&key, home) {
            let when = time.unwrap_or_else(|| {
                untimed += 1;
                modified.saturating_sub(untimed)
            });
            found.push((when, path));
        }
    }
    // The format before the entries: `<option name="recentPaths"><list><option value="…"/>`.
    if let Some(at) = text.find("<option name=\"recentPaths\">") {
        let list = &text[at..];
        let list = &list[..list.find("</list>").unwrap_or(list.len())];
        let mut rest = list;
        while let Some(at) = rest.find("<option value=\"") {
            rest = &rest[at + "<option value=\"".len()..];
            let Some(end) = rest.find('"') else {
                break;
            };
            if let Some(path) = expand(&unescape(&rest[..end]), home) {
                untimed += 1;
                found.push((modified.saturating_sub(untimed), path));
            }
        }
    }
    found
}

/// `<option name="{name}" value="…"/>` in `body`.
fn option_value<'a>(body: &'a str, name: &str) -> Option<&'a str> {
    let marker = format!("name=\"{name}\" value=\"");
    let at = body.find(&marker)? + marker.len();
    let value = &body[at..];
    Some(&value[..value.find('"')?])
}

/// A path of the list: `$USER_HOME$` is the home folder; other macros (the IDE's own folders) and
/// relative paths aren't projects to offer.
fn expand(path: &str, home: Option<&Path>) -> Option<PathBuf> {
    let path = match path.strip_prefix("$USER_HOME$") {
        Some(rest) => {
            let home = home?.to_string_lossy();
            format!("{home}{rest}")
        }
        None => path.to_string(),
    };
    // Windows lists keep `C:/Users/me/…`: in Windows' separators for Flux.
    let style = flux_platform::PathStyle::NATIVE;
    (style.is_absolute(&path) && !path.contains('$')).then(|| PathBuf::from(&*style.native(&path)))
}

/// XML's escapes in an attribute.
fn unescape(text: &str) -> String {
    text.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// The folders of a `storage.json`'s Open Recent menu, newest first, timed just before `modified`
/// (the file's change) in their order.
fn read_recent_menu(text: &str, modified: u64) -> Vec<(u64, PathBuf)> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let menu = &value["lastKnownMenubarData"]["menus"]["File"]["items"];
    let Some(items) = menu.as_array() else {
        return Vec::new();
    };
    let recent = items
        .iter()
        .find(|item| item["id"] == "submenuitem.MenubarRecentMenu")
        .and_then(|item| item["submenu"]["items"].as_array());
    let Some(recent) = recent else {
        return Vec::new();
    };
    recent
        .iter()
        .filter(|item| item["id"] == "openRecentFolder" && item["uri"]["scheme"] == "file")
        .filter_map(|item| item["uri"]["path"].as_str())
        // A URI's path: on Windows `/c:/Users/me/dev` is `C:\Users\me\dev`.
        .filter_map(|path| flux_platform::PathStyle::NATIVE.file_url_path("", path))
        .enumerate()
        .map(|(index, path)| {
            (
                modified.saturating_sub(index as u64 + 1),
                PathBuf::from(path),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A full path as the IDEs of this system write it: `/p/a`, on Windows `C:/p/a`.
    fn written(path: &str) -> String {
        if cfg!(windows) {
            format!("C:{path}")
        } else {
            path.to_string()
        }
    }

    /// The path Flux keeps for it: on Windows `C:\p\a`.
    fn kept(path: &str) -> PathBuf {
        PathBuf::from(
            flux_platform::PathStyle::NATIVE
                .native(&written(path))
                .as_ref(),
        )
    }

    fn xml() -> String {
        XML.replace("/Volumes/work/api", &written("/Volumes/work/api"))
    }

    const XML: &str = r#"<application>
  <component name="RecentProjectsManager">
    <option name="additionalInfo">
      <map>
        <entry key="$USER_HOME$/dev/old">
          <value>
            <RecentProjectMetaInfo frameTitle="old" projectWorkspaceId="1">
              <option name="activationTimestamp" value="1700000000000" />
              <option name="projectOpenTimestamp" value="1690000000000" />
            </RecentProjectMetaInfo>
          </value>
        </entry>
        <entry key="$USER_HOME$/dev/R&amp;D tools">
          <value>
            <RecentProjectMetaInfo opened="true" projectWorkspaceId="2">
              <option name="projectOpenTimestamp" value="1760000000000" />
            </RecentProjectMetaInfo>
          </value>
        </entry>
        <entry key="$APPLICATION_CONFIG_DIR$/scratches">
          <value><RecentProjectMetaInfo /></value>
        </entry>
        <entry key="/Volumes/work/api">
          <value><RecentProjectMetaInfo /></value>
        </entry>
      </map>
    </option>
    <option name="lastOpenedProject" value="$USER_HOME$/dev/R&amp;D tools" />
  </component>
</application>"#;

    #[test]
    fn xml_entries_carry_their_times_and_the_home_folder() {
        let home = kept("/Users/someone");
        let found = read_recent_xml(&xml(), 1_750_000_000_000, Some(&home));
        assert_eq!(
            found,
            vec![
                (1_700_000_000_000, kept("/Users/someone/dev/old")),
                (1_760_000_000_000, kept("/Users/someone/dev/R&D tools")),
                // No time of its own: just before the file's change.
                (1_749_999_999_999, kept("/Volumes/work/api")),
            ]
        );
    }

    #[test]
    fn the_older_plain_list_of_paths_is_read_in_order() {
        let xml = r#"<application><component name="RecentDirectoryProjectsManager">
    <option name="recentPaths">
      <list>
        <option value="$USER_HOME$/a" />
        <option value="$USER_HOME$/b" />
      </list>
    </option>
  </component></application>"#;
        let found = read_recent_xml(xml, 1000, Some(&kept("/h")));
        assert_eq!(found, vec![(999, kept("/h/a")), (998, kept("/h/b"))]);
        // Without a home folder, `$USER_HOME$` paths can't be told.
        assert!(read_recent_xml(xml, 1000, None).is_empty());
    }

    #[test]
    fn the_open_recent_menu_gives_its_folders_newest_first() {
        let json = r#"{"lastKnownMenubarData": {"menus": {"File": {"items": [
            {"id": "workbench.action.files.newUntitledFile", "label": "New"},
            {"id": "submenuitem.MenubarRecentMenu", "label": "Open Recent", "submenu": {"items": [
                {"id": "workbench.action.reopenClosedEditor"},
                {"id": "openRecentFolder", "uri": {"$mid": 1, "path": "/Users/someone/dev/flux", "scheme": "file"}},
                {"id": "openRecentWorkspace", "uri": {"path": "/Users/someone/w.code-workspace", "scheme": "file"}},
                {"id": "openRecentFolder", "uri": {"path": "/remote/x", "scheme": "vscode-remote"}},
                {"id": "openRecentFolder", "uri": {"path": "/Users/someone/dev/api", "scheme": "file"}}
            ]}}
        ]}}}}"#;
        // The URIs' paths: on Windows with the drive, `/c:/Users/…`.
        let json = if cfg!(windows) {
            json.replace("\"/Users/", "\"/c:/Users/")
        } else {
            json.to_string()
        };
        assert_eq!(
            read_recent_menu(&json, 5000),
            vec![
                (4999, kept("/Users/someone/dev/flux")),
                (4998, kept("/Users/someone/dev/api")),
            ]
        );
        assert!(read_recent_menu("not json", 5000).is_empty());
        assert!(read_recent_menu("{}", 5000).is_empty());
    }

    #[test]
    fn the_ides_lists_merge_newest_first_without_repeats() {
        let support = std::env::temp_dir().join(format!("flux-other-ides-{}", std::process::id()));
        let _ = fs::remove_dir_all(&support);
        let options = support.join(XML_IDE_FAMILY).join("Ide2026.1/options");
        fs::create_dir_all(&options).unwrap();
        fs::write(
            options.join("recentProjects.xml"),
            format!(
                r#"<map><entry key="{}"><option name="activationTimestamp" value="10" /></entry>
<entry key="{}"><option name="activationTimestamp" value="30" /></entry></map>"#,
                written("/p/older"),
                written("/p/shared")
            ),
        )
        .unwrap();
        let (vendor, prefix) = XML_IDE_VENDOR;
        let studio = support.join(vendor).join(format!("{prefix}2025.1/options"));
        fs::create_dir_all(&studio).unwrap();
        fs::write(
            studio.join("recentProjects.xml"),
            format!(
                r#"<entry key="{}"><option name="projectOpenTimestamp" value="40" /></entry>"#,
                written("/p/newest")
            ),
        )
        .unwrap();
        // Another vendor folder that isn't an IDE of the list.
        let other = support.join(vendor).join("Chrome/options");
        fs::create_dir_all(&other).unwrap();
        fs::write(
            other.join("recentProjects.xml"),
            format!(
                r#"<entry key="{}"><option name="projectOpenTimestamp" value="99" /></entry>"#,
                written("/p/not-an-ide")
            ),
        )
        .unwrap();
        let found = other_projects(&support);
        assert_eq!(
            found,
            vec![kept("/p/newest"), kept("/p/shared"), kept("/p/older")]
        );
        fs::remove_dir_all(&support).ok();
    }

    #[test]
    fn macros_other_than_the_home_folder_are_skipped() {
        assert_eq!(expand(&written("/abs/path"), None), Some(kept("/abs/path")));
        assert_eq!(expand("$PROJECT_DIR$/x", Some(&kept("/h"))), None);
        assert_eq!(expand("relative/path", None), None);
        assert_eq!(unescape("a &amp; b &quot;c&quot;"), "a & b \"c\"");
    }
}
