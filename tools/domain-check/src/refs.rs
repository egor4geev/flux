//! The references between the app's domains (AGENTS.md: the dependencies go one way). A path that
//! starts with `crate::<domain>` — in a `use`, in the code, in a macro's tokens — refers to that
//! domain. Only the app's domains count: the crates' dependencies are Cargo's business.

use proc_macro2::{TokenStream, TokenTree};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{File, ItemUse, Macro, Path, UseTree};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    pub line: usize,
    /// The domain referred to: the segment after `crate`.
    pub domain: String,
    /// What is used: the first segment after the domain that names a type or a constant (a capital
    /// letter), else the last one — `GitStore` in `crate::git::store::GitStore::new`, `push` in
    /// `crate::git::sync::push`. Moving the item inside its domain doesn't change it.
    pub item: String,
    /// The path as written, for the messages.
    pub path: String,
}

pub fn references(file: &File) -> Vec<Reference> {
    let mut collector = Collector::default();
    collector.visit_file(file);
    collector.found
}

#[derive(Default)]
struct Collector {
    found: Vec<Reference>,
}

impl Collector {
    /// `segments`: the path after `crate`.
    fn add(&mut self, line: usize, segments: &[String]) {
        let Some((domain, rest)) = segments.split_first() else {
            return;
        };
        self.found.push(Reference {
            line,
            domain: domain.clone(),
            item: item_of(domain, rest),
            path: format!("crate::{}", segments.join("::")),
        });
    }

    fn use_tree(&mut self, line: usize, prefix: &mut Vec<String>, tree: &UseTree) {
        let leaf = match tree {
            UseTree::Path(path) => {
                prefix.push(path.ident.to_string());
                self.use_tree(line, prefix, &path.tree);
                prefix.pop();
                return;
            }
            UseTree::Group(group) => {
                for tree in &group.items {
                    self.use_tree(line, prefix, tree);
                }
                return;
            }
            UseTree::Name(name) => name.ident.to_string(),
            UseTree::Rename(rename) => rename.ident.to_string(),
            UseTree::Glob(_) => "*".to_string(),
        };
        if prefix.first().is_some_and(|first| first == "crate") {
            let mut segments = prefix[1..].to_vec();
            segments.push(leaf);
            self.add(line, &segments);
        }
    }

    /// `crate :: a :: b` sequences in a macro's tokens (`format!`, `vec!`, …), which syn leaves
    /// unparsed.
    fn tokens(&mut self, stream: TokenStream) {
        let tokens: Vec<TokenTree> = stream.into_iter().collect();
        let mut i = 0;
        while i < tokens.len() {
            match &tokens[i] {
                TokenTree::Group(group) => self.tokens(group.stream()),
                TokenTree::Ident(ident) if ident == "crate" => {
                    let line = ident.span().start().line;
                    let mut segments = Vec::new();
                    while let [
                        TokenTree::Punct(a),
                        TokenTree::Punct(b),
                        TokenTree::Ident(name),
                        ..,
                    ] = &tokens[i + 1..]
                    {
                        if a.as_char() != ':' || b.as_char() != ':' {
                            break;
                        }
                        segments.push(name.to_string());
                        i += 3;
                    }
                    if !segments.is_empty() {
                        self.add(line, &segments);
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        if item.leading_colon.is_none() {
            self.use_tree(item.span().start().line, &mut Vec::new(), &item.tree);
        }
    }

    fn visit_path(&mut self, path: &'ast Path) {
        if path.leading_colon.is_none()
            && path.segments.len() >= 2
            && path.segments[0].ident == "crate"
        {
            let segments: Vec<String> = path
                .segments
                .iter()
                .skip(1)
                .map(|segment| segment.ident.to_string())
                .collect();
            self.add(path.span().start().line, &segments);
        }
        visit::visit_path(self, path);
    }

    fn visit_macro(&mut self, mac: &'ast Macro) {
        self.tokens(mac.tokens.clone());
        visit::visit_macro(self, mac);
    }
}

fn item_of(domain: &str, rest: &[String]) -> String {
    let named: Vec<&str> = rest
        .iter()
        .map(String::as_str)
        .filter(|segment| *segment != "self")
        .collect();
    if let Some(glob) = named.iter().position(|segment| *segment == "*") {
        let before = if glob == 0 { domain } else { named[glob - 1] };
        return format!("{before}::*");
    }
    named
        .iter()
        .find(|segment| segment.starts_with(|c: char| c.is_ascii_uppercase()))
        .or(named.last())
        .map_or_else(|| domain.to_string(), |segment| segment.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(source: &str) -> Vec<(usize, String, String)> {
        references(&syn::parse_file(source).unwrap())
            .into_iter()
            .map(|r| (r.line, r.domain, r.item))
            .collect()
    }

    fn pair(line: usize, domain: &str, item: &str) -> (usize, String, String) {
        (line, domain.to_string(), item.to_string())
    }

    #[test]
    fn reads_use_trees() {
        let source = "use crate::git::{self, store::GitStore, sync::push as go};\nuse crate::agents::*;\nuse gpui::App;\nuse super::x;";
        assert_eq!(
            found(source),
            [
                pair(1, "git", "git"),
                pair(1, "git", "GitStore"),
                pair(1, "git", "push"),
                pair(2, "agents", "agents::*"),
            ]
        );
    }

    #[test]
    fn reads_paths_in_code_and_in_macros() {
        let source = "fn a() {\n    let s = crate::git::store::GitStore::new();\n    let v = vec![crate::workspace::Workspace::id()];\n    println!(\"{}\", crate::base::theme::LIMIT);\n}";
        assert_eq!(
            found(source),
            [
                pair(2, "git", "GitStore"),
                pair(3, "workspace", "Workspace"),
                pair(4, "base", "LIMIT"),
            ]
        );
    }

    #[test]
    fn a_function_is_named_by_its_last_segment() {
        assert_eq!(item_of("git", &["sync".into(), "push".into()]), "push");
        assert_eq!(item_of("git", &[]), "git");
        assert_eq!(item_of("git", &["store".into(), "*".into()]), "store::*");
    }
}
