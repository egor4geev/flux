//! Where a file sits: which domain or crate, and what the layout rules see in its path. The order
//! of the app's domains lives here too.

/// The app's domains in the order of their dependencies (AGENTS.md): a domain uses the domains of
/// its own level and of the levels below. The editor and media share a level, as do the top
/// folders; the translations are below everything.
pub const DOMAINS: &[(&str, u8)] = &[
    ("i18n", 0),
    ("base", 1),
    ("terminal", 2),
    ("editor", 3),
    ("media", 3),
    ("git", 4),
    ("run", 4),
    ("debug", 4),
    ("web", 5),
    ("board", 6),
    ("agents", 7),
    ("plugins", 8),
    ("flows", 9),
    ("workspace", 10),
    ("frame", 10),
    ("project", 10),
    ("search", 10),
    ("welcome", 10),
    ("app", 10),
];

/// The layers a domain or crate puts its code in. `api` and `actions` may be single files.
pub const LAYERS: &[&str] = &["api", "actions", "model", "ui", "services"];
pub const FILE_LAYERS: &[&str] = &["api.rs", "actions.rs"];

/// The folders of a topic: one type per file in the first three, the types' code in the last.
pub const TYPE_FOLDERS: &[&str] = &["structs", "enums", "traits"];
pub const CODE_FOLDER: &str = "implementations";

/// The domains without layers (the author's decision 3, 0.9.0): the window's coordinator
/// `workspace/` stays flat — its files are the window's zones (`chats.rs`, `left_island.rs`), each
/// with the code of `Workspace` for its part of the window, and its index `workspace.rs` holds code
/// too. Its types still live apart from that code: one per file in `workspace/structs/`, `enums/`,
/// `traits/`, or in the topic folder of a zone with types of its own (`islands/`, `tabs/`).
pub const FLAT_DOMAINS: &[&str] = &["workspace"];

/// The app sits at the repository's root, next to `crates/` with the libraries.
const APP_SRC: &str = "flux-app/src/";

/// Crates outside the layout rules: the plugins' SDK, whose modules (`flux_plugin_api::git`,
/// `::view`…) are the public paths plugins are built against (the author's decision, 2026-12-18).
pub const FREE_CRATES: &[&str] = &["flux-plugin-api"];

pub fn level(domain: &str) -> Option<u8> {
    DOMAINS
        .iter()
        .find(|(name, _)| *name == domain)
        .map(|(_, level)| *level)
}

/// A domain of [`FLAT_DOMAINS`]: no layers, its files are zones.
pub fn is_flat(domain: &str) -> bool {
    FLAT_DOMAINS.contains(&domain)
}

/// What the layout rules see in a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    /// Not under the layout rules: the app's `main.rs`, the translations (`i18n/`), a crate's
    /// binaries (`main.rs`, `bin/`), the crates of [`FREE_CRATES`].
    Outside,
    /// The index of a domain or a crate: `git.rs`, `lib.rs`. `index_is_mod_rs` — the old form
    /// `welcome/mod.rs`.
    Index { index_is_mod_rs: bool },
    /// A file below a domain's folder or a crate's `src/`: its path below it, by component.
    Inside(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located {
    /// `flux-app/git`, `flux-term` — a domain of the app or a crate.
    pub unit: String,
    /// The app's domain the file belongs to, for the order of dependencies: none in other crates
    /// and in the app's `main.rs`, which may use everything.
    pub domain: Option<String>,
    pub place: Place,
}

/// Where `path` (relative to the repository's root) sits; `None` outside `flux-app/src/` and
/// `crates/*/src/` (tests, benches, build scripts). An unknown folder of the app is an error: a new
/// domain takes its place in [`DOMAINS`] first.
pub fn locate(path: &str) -> Result<Option<Located>, String> {
    if let Some(rest) = path.strip_prefix(APP_SRC) {
        return locate_in_app(path, rest).map(Some);
    }
    let Some(rest) = path.strip_prefix("crates/") else {
        return Ok(None);
    };
    let Some((krate, rest)) = rest.split_once('/') else {
        return Ok(None);
    };
    let Some(rest) = rest.strip_prefix("src/") else {
        return Ok(None);
    };
    let parts: Vec<String> = rest.split('/').map(str::to_string).collect();
    let place = match parts.as_slice() {
        _ if FREE_CRATES.contains(&krate) => Place::Outside,
        [only] if only == "lib.rs" => Place::Index {
            index_is_mod_rs: false,
        },
        [only] if only == "main.rs" => Place::Outside,
        [first, ..] if first == "bin" => Place::Outside,
        _ => Place::Inside(parts),
    };
    Ok(Some(Located {
        unit: krate.to_string(),
        domain: None,
        place,
    }))
}

fn locate_in_app(path: &str, rest: &str) -> Result<Located, String> {
    let parts: Vec<String> = rest.split('/').map(str::to_string).collect();
    if parts.len() == 1 {
        if rest == "main.rs" {
            return Ok(Located {
                unit: "flux-app".into(),
                domain: None,
                place: Place::Outside,
            });
        }
        let domain = rest.strip_suffix(".rs").unwrap_or(rest);
        return Ok(Located {
            unit: format!("flux-app/{domain}"),
            domain: Some(known(path, domain)?),
            place: Place::Index {
                index_is_mod_rs: false,
            },
        });
    }
    let domain = known(path, &parts[0])?;
    let inside = parts[1..].to_vec();
    let place = if domain == "i18n" {
        Place::Outside
    } else if inside == ["mod.rs"] {
        Place::Index {
            index_is_mod_rs: true,
        }
    } else {
        Place::Inside(inside)
    };
    Ok(Located {
        unit: format!("flux-app/{domain}"),
        domain: Some(domain),
        place,
    })
}

fn known(path: &str, domain: &str) -> Result<String, String> {
    match level(domain) {
        Some(_) => Ok(domain.to_string()),
        None => Err(format!(
            "{path}: `{domain}` is not a domain of the app: add it to DOMAINS in \
             tools/domain-check/src/rules.rs, in the order of dependencies"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(path: &str) -> Option<Place> {
        locate(path).unwrap().map(|located| located.place)
    }

    fn inside(parts: &[&str]) -> Option<Place> {
        Some(Place::Inside(parts.iter().map(|p| p.to_string()).collect()))
    }

    #[test]
    fn places_the_apps_files() {
        let index = Some(Place::Index {
            index_is_mod_rs: false,
        });
        assert_eq!(place("flux-app/src/git.rs"), index);
        assert_eq!(
            place("flux-app/src/git/ui/log.rs"),
            inside(&["ui", "log.rs"])
        );
        assert_eq!(
            place("flux-app/src/welcome/mod.rs"),
            Some(Place::Index {
                index_is_mod_rs: true
            })
        );
        assert_eq!(place("flux-app/src/main.rs"), Some(Place::Outside));
        assert_eq!(place("flux-app/src/i18n/ru/git.rs"), Some(Place::Outside));
        let located = locate("flux-app/src/git/log.rs").unwrap().unwrap();
        assert_eq!(located.unit, "flux-app/git");
        assert_eq!(located.domain.as_deref(), Some("git"));
    }

    #[test]
    fn places_the_crates_files() {
        let index = Some(Place::Index {
            index_is_mod_rs: false,
        });
        assert_eq!(place("crates/flux-term/src/lib.rs"), index);
        assert_eq!(
            place("crates/flux-term/src/model/keys.rs"),
            inside(&["model", "keys.rs"])
        );
        assert_eq!(
            place("crates/flux-update/src/bin/flux-release.rs"),
            Some(Place::Outside)
        );
        assert_eq!(place("crates/flux-term/tests/pty.rs"), None);
        assert_eq!(
            place("crates/flux-plugin-api/src/lib.rs"),
            Some(Place::Outside)
        );
        assert_eq!(
            place("crates/flux-plugin-api/src/git.rs"),
            Some(Place::Outside)
        );
        assert_eq!(place("flux-app/build.rs"), None);
        assert_eq!(place("tools/size-ratchet/src/main.rs"), None);
        let located = locate("crates/flux-term/src/api.rs").unwrap().unwrap();
        assert_eq!((located.unit.as_str(), located.domain), ("flux-term", None));
    }

    #[test]
    fn an_unknown_folder_of_the_app_is_an_error() {
        assert!(locate("flux-app/src/helpers/x.rs").is_err());
        assert!(locate("flux-app/src/helpers.rs").is_err());
    }
}
