//! What one Rust file holds: its lines and its functions with their sizes, read with syn — so
//! strings, raw strings, comments, char literals and lifetimes can't be mistaken for code.

use proc_macro2::{TokenStream, extra};
use quote::ToTokens;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Block, Ident, ImplItemFn, Item, ItemFn, ItemImpl, ItemMod, ItemTrait, Path};
use syn::{Signature, TraitItemFn, Type, Visibility};

/// A function with a body: a free function, a method, a trait's default method or a function nested
/// in another one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    /// Its path inside the file: inline modules, the impl or trait, enclosing functions —
    /// `Workspace::render`, `<Workspace as Render>::render`, `tests::parses`, `outer::inner`.
    pub name: String,
    /// The line of its signature (1-based; doc comments and attributes above it don't count).
    pub line: usize,
    /// From the signature's line to the closing brace's, both included.
    pub lines: usize,
}

#[derive(Debug)]
pub struct FileScan {
    pub lines: usize,
    /// Only `use`, `const` and `static` items: a table (translations, generated data), which the
    /// file limit leaves alone.
    pub data_only: bool,
    pub functions: Vec<Function>,
}

pub fn scan(source: &str) -> syn::Result<FileScan> {
    let parsed = syn::parse_file(source);
    let result = parsed.map(|file| {
        let mut collector = Collector::default();
        collector.visit_file(&file);
        FileScan {
            lines: source.lines().count(),
            data_only: is_data_only(&file.items),
            functions: collector.functions,
        }
    });
    // The spans' line numbers are kept per thread for every parsed file; they aren't needed after.
    extra::invalidate_current_thread_spans();
    result
}

fn is_data_only(items: &[Item]) -> bool {
    let table = |item: &Item| matches!(item, Item::Const(_) | Item::Static(_));
    items.iter().any(table)
        && items
            .iter()
            .all(|item| table(item) || matches!(item, Item::Use(_)))
}

#[derive(Default)]
struct Collector {
    scope: Vec<String>,
    functions: Vec<Function>,
}

impl Collector {
    fn function(
        &mut self,
        vis: &Visibility,
        sig: &Signature,
        block: &Block,
        body: impl FnOnce(&mut Self),
    ) {
        let sig_line = sig.span().start().line;
        let line = match vis {
            Visibility::Inherited => sig_line,
            vis => vis.span().start().line.min(sig_line),
        };
        let last = block.brace_token.span.close().end().line;
        self.functions.push(Function {
            name: self.named(&sig.ident),
            line,
            lines: last + 1 - line,
        });
        self.scoped(sig.ident.to_string(), body);
    }

    fn named(&self, ident: &Ident) -> String {
        let mut name = self.scope.join("::");
        if !name.is_empty() {
            name.push_str("::");
        }
        name.push_str(&ident.to_string());
        name
    }

    fn scoped(&mut self, segment: String, body: impl FnOnce(&mut Self)) {
        self.scope.push(segment);
        body(self);
        self.scope.pop();
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_item_fn(&mut self, item: &'ast ItemFn) {
        self.function(&item.vis, &item.sig, &item.block, |this| {
            visit::visit_item_fn(this, item)
        });
    }

    fn visit_impl_item_fn(&mut self, item: &'ast ImplItemFn) {
        self.function(&item.vis, &item.sig, &item.block, |this| {
            visit::visit_impl_item_fn(this, item)
        });
    }

    fn visit_trait_item_fn(&mut self, item: &'ast TraitItemFn) {
        match &item.default {
            Some(block) => self.function(&Visibility::Inherited, &item.sig, block, |this| {
                visit::visit_trait_item_fn(this, item)
            }),
            None => visit::visit_trait_item_fn(self, item),
        }
    }

    fn visit_item_impl(&mut self, item: &'ast ItemImpl) {
        let ty = type_name(&item.self_ty);
        let segment = match &item.trait_ {
            Some((bang, path, _)) => {
                let bang = if bang.is_some() { "!" } else { "" };
                format!("<{ty} as {bang}{}>", path_name(path))
            }
            None => ty,
        };
        self.scoped(segment, |this| visit::visit_item_impl(this, item));
    }

    fn visit_item_trait(&mut self, item: &'ast ItemTrait) {
        self.scoped(item.ident.to_string(), |this| {
            visit::visit_item_trait(this, item)
        });
    }

    fn visit_item_mod(&mut self, item: &'ast ItemMod) {
        self.scoped(item.ident.to_string(), |this| {
            visit::visit_item_mod(this, item)
        });
    }
}

/// `Workspace`, `Cache<K, V>`, `&'a str`: the last segment of a path with its generic arguments, so
/// `impl From<String> for X` and `impl From<&str> for X` stay apart.
fn type_name(ty: &Type) -> String {
    match ty {
        Type::Path(path) if path.qself.is_none() => path_name(&path.path),
        ty => compact(ty.to_token_stream()),
    }
}

fn path_name(path: &Path) -> String {
    match path.segments.last() {
        Some(last) => format!(
            "{}{}",
            last.ident,
            compact(last.arguments.to_token_stream())
        ),
        None => compact(path.to_token_stream()),
    }
}

/// Tokens as a person writes them: `Vec<u8>` rather than `Vec < u8 >`.
fn compact(tokens: TokenStream) -> String {
    let spaced = tokens.to_string();
    let chars: Vec<char> = spaced.chars().collect();
    let mut out = String::with_capacity(spaced.len());
    for (i, &c) in chars.iter().enumerate() {
        if c == ' ' {
            let prev = out.chars().last().unwrap_or(' ');
            let next = chars.get(i + 1).copied().unwrap_or(' ');
            if "<([&:".contains(prev) || "<>()[],;:".contains(next) {
                continue;
            }
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn functions(source: &str) -> Vec<(String, usize, usize)> {
        let scan = scan(source).expect("parses");
        scan.functions
            .into_iter()
            .map(|f| (f.name, f.line, f.lines))
            .collect()
    }

    #[test]
    fn counts_from_the_signature_to_the_closing_brace() {
        let source = "/// Docs\n/// more\n#[inline]\n#[cfg(test)]\npub(crate) async fn a(\n    x: u8,\n) {\n    let _ = x;\n}\nfn b() {}\n";
        assert_eq!(functions(source), [("a".into(), 5, 5), ("b".into(), 10, 1)]);
    }

    #[test]
    fn strings_comments_and_lifetimes_are_not_code() {
        let source = r####"
fn a<'a>(s: &'a str) -> char {
    let _ = "fn fake() { }";
    let _ = r#"} fn raw() { "#;
    let _ = r##"}"# fn deeper() {"##;
    let _ = b"fn bytes() {}";
    // fn commented() {
    /* } fn block() { /* nested } */ */
    let _ = '{';
    let _ = '}';
    let _ = "\"}";
    'x'
}
fn b() {}
"####;
        assert_eq!(
            functions(source),
            [("a".into(), 2, 12), ("b".into(), 14, 1)]
        );
    }

    #[test]
    fn methods_are_named_by_their_type_and_trait() {
        let source = "
struct W;
impl W { fn render(&self) {} }
impl Render for W { fn render(&self) {} }
impl From<String> for W { fn from(_: String) -> Self { W } }
impl From<&str> for W { fn from(_: &str) -> Self { W } }
impl<T: Clone> Cache<T> { pub fn get(&self) {} }
impl<'a> Trait for &'a W { fn f(&self) {} }
trait Tr { fn with_body(&self) {} fn without(&self); }
";
        let names: Vec<_> = functions(source).into_iter().map(|f| f.0).collect();
        assert_eq!(
            names,
            [
                "W::render",
                "<W as Render>::render",
                "<W as From<String>>::from",
                "<W as From<&str>>::from",
                "Cache<T>::get",
                "<&'a W as Trait>::f",
                "Tr::with_body",
            ]
        );
    }

    #[test]
    fn nested_functions_and_modules_have_their_own_entries() {
        let source = "
fn outer() {
    fn inner() {
        let f = |x: u8| { x + 1 };
        let _ = f(1);
    }
    struct Local;
    impl Local { fn m(&self) {} }
}
mod tests {
    #[test]
    fn works() {}
}
";
        assert_eq!(
            functions(source),
            [
                ("outer".into(), 2, 8),
                ("outer::inner".into(), 3, 4),
                ("outer::Local::m".into(), 8, 1),
                ("tests::works".into(), 12, 1),
            ]
        );
    }

    #[test]
    fn functions_inside_macro_calls_are_not_counted() {
        let source = "
macro_rules! m { () => { fn generated() {\n\n\n} }; }
m!();
thread_local! { static X: u8 = 0; }
fn real() {
    println!(\"{}\", \"fn not_this() {}\");
}
";
        assert_eq!(functions(source), [("real".into(), 8, 3)]);
    }

    #[test]
    fn tables_are_data_only() {
        let table = "//! Translations.\nuse super::X;\npub(super) const STRINGS: &[(&str, &str)] = &[\n    (\"a\", \"b\"),\n];\n#[rustfmt::skip]\nstatic MORE: &[u8] = &[1];\n";
        assert!(scan(table).unwrap().data_only);
        assert!(!scan("const A: u8 = 1;\nfn f() {}\n").unwrap().data_only);
        assert!(!scan("use a::b;\n").unwrap().data_only);
        assert!(!scan("const A: u8 = 1;\nstruct S;\n").unwrap().data_only);
    }

    #[test]
    fn lines_are_physical_lines() {
        assert_eq!(scan("fn a() {}\n\n// c\n").unwrap().lines, 3);
        assert_eq!(scan("fn a() {}").unwrap().lines, 1);
    }

    #[test]
    fn unparsable_files_are_errors() {
        assert!(scan("fn a( {").is_err());
    }
}
