use super::names::reserved_on_windows;
use crate::project::model::new_project::IdentifierKind;

/// Cargo's limit isn't in the compiler but on the registry; a longer name serves nobody.
const MAX_CARGO: usize = 64;
/// npm's limit.
const MAX_NPM: usize = 214;
const MAX_GO: usize = 255;

/// The keywords of Rust and the names Cargo keeps for itself: the standard crates and the folders of
/// `target/`.
const CARGO_RESERVED: &[&str] = &[
    "abstract",
    "alloc",
    "as",
    "async",
    "await",
    "become",
    "box",
    "break",
    "build",
    "const",
    "continue",
    "core",
    "crate",
    "deps",
    "do",
    "dyn",
    "else",
    "enum",
    "examples",
    "extern",
    "false",
    "final",
    "fn",
    "for",
    "gen",
    "if",
    "impl",
    "in",
    "incremental",
    "let",
    "loop",
    "macro",
    "match",
    "mod",
    "move",
    "mut",
    "override",
    "priv",
    "proc-macro",
    "proc_macro",
    "pub",
    "ref",
    "return",
    "self",
    "static",
    "std",
    "struct",
    "super",
    "test",
    "trait",
    "true",
    "try",
    "type",
    "typeof",
    "unsafe",
    "unsized",
    "use",
    "virtual",
    "where",
    "while",
    "yield",
];

/// A package can't depend on one with its own name; the rest npm refuses by itself.
const NPM_RESERVED: &[&str] = &[
    "node_modules",
    "favicon.ico",
    "react",
    "react-dom",
    "typescript",
    "vite",
    "vue",
    "vue-tsc",
];

/// The dependency of a plugin.
const SDK: &str = "flux-plugin-api";

impl IdentifierKind {
    /// An identifier made of the folder's name: "Мой проект" → `moy-proekt`.
    pub(crate) fn suggest(self, name: &str) -> String {
        let mut id = slug(name);
        if id.is_empty() {
            id = "project".into();
        }
        if id.starts_with(|c: char| c.is_ascii_digit()) {
            id.insert_str(0, "app-");
        }
        // Letters, digits and hyphens only: cut anywhere.
        id.truncate(MAX_CARGO - "-app".len());
        let mut id = id.trim_end_matches('-').to_string();
        if self == IdentifierKind::Go {
            id.insert_str(0, "example.com/");
        }
        if !self.accepts(&id) {
            id.push_str("-app");
        }
        id
    }

    pub(crate) fn accepts(self, id: &str) -> bool {
        match self {
            IdentifierKind::Cargo => is_cargo_name(id),
            // The plugin's id takes only lowercase words joined by hyphens.
            IdentifierKind::Plugin => {
                is_cargo_name(id)
                    && id != SDK
                    && id.split('-').all(|word| {
                        !word.is_empty()
                            && word
                                .chars()
                                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                    })
            }
            IdentifierKind::Npm => is_npm_name(id),
            IdentifierKind::Go => is_go_module(id),
        }
    }
}

fn is_cargo_name(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        && id != "_"
        && id.len() <= MAX_CARGO
        && !CARGO_RESERVED.contains(&id.to_ascii_lowercase().as_str())
        && !reserved_on_windows(id)
}

/// `atlas` or `@scope/atlas`.
fn is_npm_name(id: &str) -> bool {
    let part = |part: &str| {
        part.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
            && part.chars().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_' | '.')
            })
    };
    let fits = match id.strip_prefix('@') {
        Some(scoped) => scoped
            .split_once('/')
            .is_some_and(|(scope, name)| part(scope) && part(name)),
        None => part(id),
    };
    fits && id.len() <= MAX_NPM && !NPM_RESERVED.contains(&id)
}

/// A module's path: names of letters, digits and `-._~` between `/`.
fn is_go_module(id: &str) -> bool {
    let element = |name: &str| {
        !name.is_empty()
            && !name.starts_with('.')
            && !name.ends_with('.')
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~'))
            && !reserved_on_windows(name)
    };
    id.len() <= MAX_GO && !id.starts_with('-') && id.split('/').all(element)
}

/// Lowercase Latin letters and digits, the words joined by hyphens.
fn slug(name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
        } else if let Some(latin) = latin(c) {
            slug.push_str(latin);
        } else if (c.is_whitespace() || matches!(c, '_' | '-' | '.')) && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.trim_matches('-').to_string()
}

fn latin(c: char) -> Option<&'static str> {
    Some(match c {
        'а' => "a",
        'б' => "b",
        'в' => "v",
        'г' => "g",
        'д' => "d",
        'е' | 'ё' | 'э' => "e",
        'ж' => "zh",
        'з' => "z",
        'и' => "i",
        'й' | 'ы' => "y",
        'к' => "k",
        'л' => "l",
        'м' => "m",
        'н' => "n",
        'о' => "o",
        'п' => "p",
        'р' => "r",
        'с' => "s",
        'т' => "t",
        'у' => "u",
        'ф' => "f",
        'х' => "h",
        'ц' => "ts",
        'ч' => "ch",
        'ш' => "sh",
        'щ' => "sch",
        'ъ' | 'ь' => "",
        'ю' => "yu",
        'я' => "ya",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [IdentifierKind; 4] = [
        IdentifierKind::Cargo,
        IdentifierKind::Npm,
        IdentifierKind::Go,
        IdentifierKind::Plugin,
    ];

    #[test]
    fn identifiers_made_of_names() {
        for (name, id) in [
            ("atlas", "atlas"),
            ("Atlas", "atlas"),
            ("Мой проект", "moy-proekt"),
            ("Щётка & ёж", "schetka-ezh"),
            ("  my__app  ", "my-app"),
            ("2048", "app-2048"),
            ("日本", "project"),
            ("нул", "nul-app"),
            ("test", "test-app"),
            ("match", "match-app"),
        ] {
            assert_eq!(IdentifierKind::Cargo.suggest(name), id, "{name}");
        }
        assert_eq!(IdentifierKind::Npm.suggest("React"), "react-app");
        assert_eq!(IdentifierKind::Npm.suggest("test"), "test");
        assert_eq!(IdentifierKind::Go.suggest("Атлас"), "example.com/atlas");
        assert_eq!(
            IdentifierKind::Plugin.suggest("Flux Plugin API"),
            "flux-plugin-api-app"
        );
    }

    #[test]
    fn a_suggestion_is_always_accepted() {
        let long = "очень длинное имя ".repeat(12);
        let names = [
            "",
            "-",
            "...",
            "&",
            "Мой проект",
            "std",
            "vue",
            "con",
            "node_modules",
            "favicon.ico",
            "a-",
            "_",
            "9 жизней",
            "🦀",
            &long,
        ];
        for kind in KINDS {
            for name in names.iter().chain(CARGO_RESERVED).chain(NPM_RESERVED) {
                let id = kind.suggest(name);
                assert!(kind.accepts(&id), "{kind:?}: {name:?} → {id:?}");
            }
        }
    }

    #[test]
    fn each_tool_has_its_own_rules() {
        use IdentifierKind::{Cargo, Go, Npm, Plugin};
        for (kind, good, bad) in [
            (
                Cargo,
                &["My_App", "a1"][..],
                &["", "1a", "a.b", "a b", "ёж", "self", "a/b", "nul"][..],
            ),
            (
                Npm,
                &["my.app", "@me/app", "2048"],
                &["", "My", ".a", "@me", "@/a", "a/b", "react", "a\"b"],
            ),
            (
                Go,
                &["atlas", "github.com/Me/atlas_1"],
                &["", "/a", "a//b", "a/", "a b", "a/../b", "ёж/a", "a/con"],
            ),
            (
                Plugin,
                &["my-app", "a1"],
                &["My", "a_b", "a--b", "a-", "flux-plugin-api"],
            ),
        ] {
            for id in good {
                assert!(kind.accepts(id), "{kind:?}: {id:?}");
            }
            for id in bad {
                assert!(!kind.accepts(id), "{kind:?}: {id:?}");
            }
        }
    }
}
