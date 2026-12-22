//! The layout rules (AGENTS.md): the code of a domain or crate lives in a layer; a topic with its own
//! types is a folder — one type per file in `structs/`, `enums/`, `traits/`, the code of the types in
//! `implementations/`; an index holds only `mod` and `use`. Test code (`#[cfg(test)]`) is free, and
//! so are the actions with fields (`#[derive(Action)] struct`) in a domain's `actions.rs`. A flat
//! domain (`rules::FLAT_DOMAINS`, `workspace`) has no layers: its index and the files directly in
//! its folder (its zones, `actions.rs` among them) hold code with `impl` blocks — but no types,
//! which go one per file to its `structs/`, `enums/`, `traits/` or to a zone's topic folder.

use std::collections::HashSet;

use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{Attribute, File, Item, Path, Token, Type};

use crate::rules::{CODE_FOLDER, FILE_LAYERS, LAYERS, Located, Place, TYPE_FOLDERS, is_flat};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub line: usize,
    pub message: String,
}

fn at(line: usize, message: impl Into<String>) -> Finding {
    Finding {
        line,
        message: message.into(),
    }
}

/// The rules of one file. `is_index`: a topic's index, a file with a folder of its name next to
/// it (`ui/view.rs` and `ui/view/`).
pub fn check_file(located: &Located, is_index: bool, file: &File) -> Vec<Finding> {
    let flat = located.domain.as_deref().is_some_and(is_flat);
    let mut findings = Vec::new();
    match &located.place {
        Place::Outside => {}
        Place::Index { index_is_mod_rs } => {
            if *index_is_mod_rs {
                findings.push(at(
                    1,
                    "a domain's index is `<domain>.rs` next to its folder, not `mod.rs` inside it",
                ));
            }
            if flat {
                let code = Code {
                    impls: true,
                    actions: false,
                };
                code_items(code, &file.items, &mut findings);
            } else {
                index_items(&file.items, &mut findings);
            }
        }
        Place::Inside(parts) => {
            if flat && !in_flat_domain(parts) {
                findings.push(at(
                    1,
                    "not in its place: a file of a flat domain is a zone directly in its folder, \
                     a type in its structs/, enums/ or traits/, or a file of a zone's topic folder",
                ));
            } else if !flat && !in_layer(parts) {
                findings.push(at(
                    1,
                    "not in a layer: the file goes under api/, model/, ui/ or services/ (or is \
                     api.rs, actions.rs)",
                ));
            }
            if parts.last().is_some_and(|name| name == "mod.rs") {
                findings.push(at(
                    1,
                    "no mod.rs: a folder's index is named after the folder (`view.rs` next to `view/`)",
                ));
            }
            let folder = parts.len().checked_sub(2).map(|i| parts[i].as_str());
            if is_index {
                index_items(&file.items, &mut findings);
            } else if let Some(kind) = folder.filter(|kind| TYPE_FOLDERS.contains(kind)) {
                type_file(kind, &file.items, &mut findings);
            } else {
                let code = Code {
                    impls: folder == Some(CODE_FOLDER) || (flat && parts.len() == 1),
                    actions: parts.as_slice() == ["actions.rs"],
                };
                code_items(code, &file.items, &mut findings);
            }
        }
    }
    findings
}

fn in_layer(parts: &[String]) -> bool {
    match parts {
        [file] => FILE_LAYERS.contains(&file.as_str()),
        [layer, _, ..] => LAYERS.contains(&layer.as_str()),
        [] => false,
    }
}

/// A file of a flat domain: a zone directly in its folder, a type in its `structs/`, `enums/`,
/// `traits/`, or a file of a zone's topic folder (`islands/structs/island_look.rs`).
fn in_flat_domain(parts: &[String]) -> bool {
    let kinds = |name: &str| TYPE_FOLDERS.contains(&name) || name == CODE_FOLDER;
    match parts {
        [_] => true,
        [kind, _] => TYPE_FOLDERS.contains(&kind.as_str()),
        [_, kind, _] => kinds(kind),
        _ => false,
    }
}

/// An index: `mod` lines (inline layer modules hold `mod` lines too) and `use` re-exports.
fn index_items(items: &[Item], findings: &mut Vec<Finding>) {
    for item in items.iter().filter(|item| !is_test(attrs(item))) {
        match item {
            Item::Use(_) | Item::ExternCrate(_) => {}
            Item::Mod(module) => {
                if let Some((_, inner)) = &module.content {
                    index_items(inner, findings);
                }
            }
            other => findings.push(at(
                line(other),
                format!(
                    "an index holds only `mod` and `use`: {} goes into a file of its layer",
                    describe(other)
                ),
            )),
        }
    }
}

/// A file of `structs/`, `enums/` or `traits/`: its one type, the `use` lines and the type aliases
/// it needs.
fn type_file(kind: &str, items: &[Item], findings: &mut Vec<Finding>) {
    let mut types = Vec::new();
    for item in items.iter().filter(|item| !is_test(attrs(item))) {
        let found_kind = match item {
            Item::Struct(_) | Item::Union(_) => "structs",
            Item::Enum(_) => "enums",
            Item::Trait(_) | Item::TraitAlias(_) => "traits",
            Item::Use(_) | Item::Type(_) => continue,
            other => {
                findings.push(at(
                    line(other),
                    format!(
                        "a file of {kind}/ holds its type only: {} goes to implementations/",
                        describe(other)
                    ),
                ));
                continue;
            }
        };
        if found_kind == kind {
            types.push(describe(item));
        } else {
            findings.push(at(
                line(item),
                format!("{} belongs in {found_kind}/, not {kind}/", describe(item)),
            ));
        }
    }
    if types.len() != 1 {
        let listed = if types.is_empty() {
            "none".to_string()
        } else {
            types.join(", ")
        };
        findings.push(at(
            1,
            format!("a file of {kind}/ holds exactly one type: here {listed}"),
        ));
    }
}

/// What a file of code may hold besides code.
#[derive(Clone, Copy)]
struct Code {
    /// The `impl` blocks: of the topic's types in `implementations/`; in a flat domain's index and
    /// zones, of `Workspace` for the zone and of the zone's own types.
    impls: bool,
    /// The domain's `actions.rs`: the actions with fields (`#[derive(Action)] struct`) live there
    /// with the others, not one per file in `structs/`.
    actions: bool,
}

/// Code: no types (they live in `structs/`, `enums/`, `traits/`), and `impl` blocks only in
/// `implementations/`.
fn code_items(code: Code, items: &[Item], findings: &mut Vec<Finding>) {
    for item in items.iter().filter(|item| !is_test(attrs(item))) {
        match item {
            Item::Struct(action) if code.actions && derives_action(&action.attrs) => {}
            Item::Struct(_)
            | Item::Enum(_)
            | Item::Union(_)
            | Item::Trait(_)
            | Item::TraitAlias(_) => {
                findings.push(at(
                    line(item),
                    format!(
                        "{} is a type: types live apart from code, one per file in the topic's \
                         structs/, enums/ or traits/",
                        describe(item)
                    ),
                ));
            }
            Item::Impl(_) if !code.impls => findings.push(at(
                line(item),
                format!(
                    "{} outside implementations/: the code of a type goes to \
                     implementations/<type>.rs of its topic",
                    describe(item)
                ),
            )),
            Item::Mod(module) => {
                if let Some((_, inner)) = &module.content {
                    code_items(code, inner, findings);
                }
            }
            _ => {}
        }
    }
}

/// `#[derive(…, Action)]` — gpui's action with fields.
fn derives_action(attrs: &[Attribute]) -> bool {
    attrs
        .iter()
        .filter(|attr| attr.path().is_ident("derive"))
        .any(|attr| {
            attr.parse_args_with(Punctuated::<Path, Token![,]>::parse_terminated)
                .is_ok_and(|paths| {
                    paths.iter().any(|path| {
                        path.segments
                            .last()
                            .is_some_and(|last| last.ident == "Action")
                    })
                })
        })
}

/// The files that break "a topic folder holds only `structs/`, `enums/`, `traits/` and
/// `implementations/`": indexes into `files`, each `(unit, path below the unit)`.
pub fn strays(files: &[(String, Vec<String>)]) -> HashSet<usize> {
    let kinds = |name: &str| TYPE_FOLDERS.contains(&name) || name == CODE_FOLDER;
    let topics: HashSet<(&str, &[String])> = files
        .iter()
        .filter(|(_, parts)| parts.len() >= 3 && kinds(&parts[parts.len() - 2]))
        .map(|(unit, parts)| (unit.as_str(), &parts[..parts.len() - 2]))
        .collect();
    let mut strays = HashSet::new();
    for (index, (unit, parts)) in files.iter().enumerate() {
        for depth in 1..parts.len() {
            if topics.contains(&(unit.as_str(), &parts[..depth]))
                && !(parts.len() == depth + 2 && kinds(&parts[depth]))
            {
                strays.insert(index);
            }
        }
    }
    strays
}

/// `#[cfg(test)]` and the like — but not `#[cfg(not(test))]`.
fn is_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        if !attr.path().is_ident("cfg") {
            return false;
        }
        let Ok(list) = attr.meta.require_list() else {
            return false;
        };
        let tokens: String = list
            .tokens
            .to_string()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        tokens
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|word| word == "test")
            && !tokens.contains("not(test)")
    })
}

fn attrs(item: &Item) -> &[Attribute] {
    match item {
        Item::Const(i) => &i.attrs,
        Item::Enum(i) => &i.attrs,
        Item::ExternCrate(i) => &i.attrs,
        Item::Fn(i) => &i.attrs,
        Item::ForeignMod(i) => &i.attrs,
        Item::Impl(i) => &i.attrs,
        Item::Macro(i) => &i.attrs,
        Item::Mod(i) => &i.attrs,
        Item::Static(i) => &i.attrs,
        Item::Struct(i) => &i.attrs,
        Item::Trait(i) => &i.attrs,
        Item::TraitAlias(i) => &i.attrs,
        Item::Type(i) => &i.attrs,
        Item::Union(i) => &i.attrs,
        Item::Use(i) => &i.attrs,
        _ => &[],
    }
}

fn line(item: &Item) -> usize {
    item.span().start().line
}

fn describe(item: &Item) -> String {
    match item {
        Item::Const(i) => format!("const `{}`", i.ident),
        Item::Enum(i) => format!("enum `{}`", i.ident),
        Item::Fn(i) => format!("fn `{}`", i.sig.ident),
        Item::Impl(i) => format!("`impl {}`", type_name(&i.self_ty)),
        Item::Macro(i) => match i.mac.path.get_ident() {
            Some(name) => format!("`{name}!`"),
            None => "a macro".to_string(),
        },
        Item::Mod(i) => format!("mod `{}`", i.ident),
        Item::Static(i) => format!("static `{}`", i.ident),
        Item::Struct(i) => format!("struct `{}`", i.ident),
        Item::Trait(i) => format!("trait `{}`", i.ident),
        Item::TraitAlias(i) => format!("trait `{}`", i.ident),
        Item::Type(i) => format!("type `{}`", i.ident),
        Item::Union(i) => format!("union `{}`", i.ident),
        _ => "an item".to_string(),
    }
}

fn type_name(ty: &Type) -> String {
    match ty {
        Type::Path(path) => path
            .path
            .segments
            .last()
            .map_or_else(|| "…".to_string(), |segment| segment.ident.to_string()),
        Type::Reference(reference) => type_name(&reference.elem),
        _ => "…".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The findings of a file below a crate's `src/`.
    fn findings(path: &str, is_index: bool, source: &str) -> Vec<String> {
        let parts = path.split('/').map(str::to_string).collect();
        let located = Located {
            unit: "flux-term".into(),
            domain: None,
            place: Place::Inside(parts),
        };
        listed(&located, is_index, source)
    }

    /// The findings of a file of the app, by its path from the repository's root.
    fn app_findings(path: &str, is_index: bool, source: &str) -> Vec<String> {
        let located = crate::rules::locate(path).unwrap().unwrap();
        listed(&located, is_index, source)
    }

    fn listed(located: &Located, is_index: bool, source: &str) -> Vec<String> {
        let file = syn::parse_file(source).unwrap();
        check_file(located, is_index, &file)
            .into_iter()
            .map(|f| format!("{}: {}", f.line, f.message))
            .collect()
    }

    #[test]
    fn a_file_outside_the_layers_is_reported() {
        assert_eq!(findings("log.rs", false, "fn a() {}").len(), 1);
        assert_eq!(findings("model.rs", false, "fn a() {}").len(), 1);
        assert!(findings("model/log.rs", false, "fn a() {}").is_empty());
        assert!(findings("actions.rs", false, "fn init() {}").is_empty());
        assert!(findings("api.rs", true, "mod enums { pub(super) mod side; }").is_empty());
    }

    #[test]
    fn types_live_one_per_file_in_their_folders() {
        assert!(
            findings(
                "model/keys/structs/modifiers.rs",
                false,
                "use x::Y;\npub struct Modifiers;"
            )
            .is_empty()
        );
        assert!(findings("api/enums/side.rs", false, "pub enum Side { Left }").is_empty());
        let two = findings(
            "model/keys/structs/modifiers.rs",
            false,
            "struct A;\nstruct B;",
        );
        assert_eq!(
            two,
            ["1: a file of structs/ holds exactly one type: here struct `A`, struct `B`"]
        );
        let misplaced = findings("model/keys/structs/side.rs", false, "enum Side {}");
        assert_eq!(misplaced.len(), 2, "{misplaced:?}");
        let with_code = findings("model/keys/structs/a.rs", false, "struct A;\nimpl A {}");
        assert_eq!(with_code.len(), 1, "{with_code:?}");
    }

    #[test]
    fn code_holds_no_types_and_impls_only_in_implementations() {
        let typed = findings("model/keys.rs", false, "fn a() {}\nstruct A;");
        assert_eq!(typed.len(), 1, "{typed:?}");
        assert!(typed[0].starts_with("2: struct `A` is a type"));
        let implemented = findings("model/keys.rs", false, "impl A {}");
        assert_eq!(implemented.len(), 1, "{implemented:?}");
        assert!(
            findings(
                "model/keys/implementations/a.rs",
                false,
                "impl A { fn a() {} }"
            )
            .is_empty()
        );
        let nested = findings(
            "model/keys/implementations/a.rs",
            false,
            "mod inner { struct B; }",
        );
        assert_eq!(nested.len(), 1, "{nested:?}");
    }

    #[test]
    fn actions_with_fields_live_in_actions_rs() {
        let action = "#[derive(Clone, PartialEq, Debug, Action)]\n#[action(namespace = git, no_json)]\npub struct CheckoutRef {\n    pub name: String,\n}\n";
        assert!(findings("actions.rs", false, action).is_empty());
        assert_eq!(findings("model/store.rs", false, action).len(), 1);
        let plain = findings("actions.rs", false, "#[derive(Clone)]\nstruct Menu;");
        assert_eq!(plain.len(), 1, "{plain:?}");
        let gpui = findings("actions.rs", false, "#[derive(gpui::Action)]\nstruct Open;");
        assert!(gpui.is_empty(), "{gpui:?}");
    }

    #[test]
    fn tests_are_free() {
        let source =
            "fn a() {}\n#[cfg(test)]\nmod tests {\n    struct Sandbox;\n    impl Sandbox {}\n}\n";
        assert!(findings("model/keys.rs", false, source).is_empty());
        let not_test = "#[cfg(not(test))]\nstruct A;";
        assert_eq!(findings("model/keys.rs", false, not_test).len(), 1);
    }

    #[test]
    fn an_index_holds_only_mod_and_use() {
        let index = "//! Docs\nmod model {\n    pub(crate) mod panes;\n}\npub(crate) use model::panes::Pane;\n";
        assert!(findings("ui/view.rs", true, index).is_empty());
        let with_fn = findings(
            "ui/view.rs",
            true,
            "mod structs { pub(super) mod a; }\nfn helper() {}",
        );
        assert_eq!(with_fn.len(), 1, "{with_fn:?}");
        let mod_rs = app_findings("flux-app/src/welcome/mod.rs", false, "fn init() {}");
        assert_eq!(mod_rs.len(), 2, "{mod_rs:?}");
    }

    const ZONE: &str =
        "impl Workspace {\n    fn a(&self) {}\n}\nfn helper() {}\nconst GAP: f32 = 1.;\n";
    const ONE_STRUCT: &str = "use x::Y;\npub struct Modal {\n    view: Y,\n}\n";

    #[test]
    fn a_zone_of_a_flat_domain_holds_code_but_no_types() {
        assert!(app_findings("flux-app/src/workspace/chats.rs", false, ZONE).is_empty());
        let typed = app_findings(
            "flux-app/src/workspace/modals.rs",
            false,
            "struct Modal;\nimpl Modal {}\n",
        );
        assert_eq!(typed.len(), 1, "{typed:?}");
        assert!(
            typed[0].starts_with("1: struct `Modal` is a type"),
            "{typed:?}"
        );
        let in_git = app_findings("flux-app/src/git/chats.rs", false, ZONE);
        assert_eq!(in_git.len(), 2, "{in_git:?}");
        let mod_rs = app_findings("flux-app/src/workspace/mod.rs", false, ZONE);
        assert_eq!(mod_rs.len(), 1, "{mod_rs:?}");
    }

    #[test]
    fn a_flat_domains_index_holds_code_but_no_types() {
        let index = "mod chats;\nmod structs {\n    pub(super) mod modal;\n}\npub use structs::modal::Modal;\nactions!(workspace, [Open]);\npub fn init() {}\nimpl Render for Workspace {}\n";
        assert!(app_findings("flux-app/src/workspace.rs", false, index).is_empty());
        let typed = app_findings("flux-app/src/workspace.rs", false, "pub struct Workspace;");
        assert_eq!(typed.len(), 1, "{typed:?}");
        let in_git = app_findings("flux-app/src/git.rs", false, index);
        assert_eq!(in_git.len(), 3, "{in_git:?}");
    }

    #[test]
    fn a_flat_domains_actions_hold_code_and_the_actions_with_fields() {
        let actions = "#[derive(Clone, PartialEq, Debug, Action)]\npub struct OpenProject(pub PathBuf);\nimpl Workspace {\n    fn register(&self) {}\n}\n";
        assert!(app_findings("flux-app/src/workspace/actions.rs", false, actions).is_empty());
        let elsewhere = app_findings("flux-app/src/workspace/chats.rs", false, actions);
        assert_eq!(elsewhere.len(), 1, "{elsewhere:?}");
        let plain = app_findings("flux-app/src/workspace/actions.rs", false, "struct Menu;");
        assert_eq!(plain.len(), 1, "{plain:?}");
        let in_git = app_findings("flux-app/src/git/actions.rs", false, actions);
        assert_eq!(in_git.len(), 1, "{in_git:?}");
    }

    #[test]
    fn a_flat_domains_types_live_one_per_file() {
        let structs = "flux-app/src/workspace/structs/modal.rs";
        assert!(app_findings(structs, false, ONE_STRUCT).is_empty());
        let two = app_findings(structs, false, "struct A;\nstruct B;");
        assert_eq!(
            two,
            ["1: a file of structs/ holds exactly one type: here struct `A`, struct `B`"]
        );
        let enums = "flux-app/src/workspace/enums/source.rs";
        assert!(app_findings(enums, false, "pub enum Source { Dialog }").is_empty());
        let topic = "flux-app/src/workspace/islands/structs/island_look.rs";
        assert!(app_findings(topic, false, ONE_STRUCT).is_empty());
        let code = "flux-app/src/workspace/islands/implementations/island_look.rs";
        assert!(app_findings(code, false, "impl IslandLook {}").is_empty());
        let topic_index = "mod structs {\n    pub(super) mod island_look;\n}\npub(super) use structs::island_look::IslandLook;\n";
        let islands = "flux-app/src/workspace/islands.rs";
        assert!(app_findings(islands, true, topic_index).is_empty());
        let with_code = app_findings(islands, true, "mod structs {}\nfn helper() {}");
        assert_eq!(with_code.len(), 1, "{with_code:?}");
        let in_git = app_findings("flux-app/src/git/structs/modal.rs", false, ONE_STRUCT);
        assert_eq!(in_git.len(), 1, "{in_git:?}");
        let in_git_topic = app_findings("flux-app/src/git/islands/structs/a.rs", false, ONE_STRUCT);
        assert_eq!(in_git_topic.len(), 1, "{in_git_topic:?}");
    }

    #[test]
    fn a_flat_domain_keeps_its_files_in_their_places() {
        let deep = app_findings("flux-app/src/workspace/islands/deeper/x.rs", false, ZONE);
        assert!(deep[0].contains("not in its place"), "{deep:?}");
        let code_folder = app_findings(
            "flux-app/src/workspace/implementations/x.rs",
            false,
            "impl Workspace {}",
        );
        assert_eq!(code_folder.len(), 1, "{code_folder:?}");
        let layered = app_findings("flux-app/src/workspace/ui/chats.rs", false, ZONE);
        assert!(layered[0].contains("not in its place"), "{layered:?}");
    }

    #[test]
    fn a_topic_folder_holds_only_its_four_folders() {
        let files: Vec<(String, Vec<String>)> = [
            "model/content/structs/cursor.rs",
            "model/content/implementations/palette.rs",
            "model/content/stray.rs",
            "model/content/structs/deeper/x.rs",
            "model/content.rs",
            "ui/log.rs",
        ]
        .iter()
        .map(|p| {
            (
                "flux-term".to_string(),
                p.split('/').map(str::to_string).collect(),
            )
        })
        .collect();
        let mut strays: Vec<usize> = strays(&files).into_iter().collect();
        strays.sort();
        assert_eq!(strays, [2, 3]);
    }
}
