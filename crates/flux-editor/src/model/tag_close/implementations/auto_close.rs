//! Building the auto-close transaction after typing `>` or `/` in markup/JSX.

use flux_core::{Assoc, ChangeSet, Range as Cursor, Rope, Selection, Transaction};
use flux_syntax::Syntax;

use crate::model::tag_close::TagSyntax;
use crate::model::tag_close::implementations::scanning::{
    inside_html_comment_text, is_void_tag, nearest_unclosed_tag, opening_tag_before_gt,
    tag_already_closed,
};
use crate::model::tag_close::implementations::syntax_context::{
    context_at, jsx_gt_is_rejected_by_tree, tree_opening_tag_at,
};

/// Computes a synchronous tag auto-close transaction right after `typed` was inserted into `text`.
///
/// - When `typed == ">"`: inserts `</name>` behind each matching cursor (`<div>|</div>`).
/// - When `typed == "/"` right after `<`: completes the nearest unclosed tag (`</div>|`).
///
/// Returns `None` when nothing should be auto-closed.
pub fn auto_close(
    text: &Rope,
    selection: &Selection,
    typed: &str,
    syntax: Option<&Syntax>,
) -> Option<Transaction> {
    let closing_slash = match typed {
        ">" => false,
        "/" => true,
        _ => return None,
    };
    let syntax = syntax?;
    let mut changes: Vec<(usize, usize, Option<String>)> = Vec::new();
    let mut assoc_per_cursor: Vec<Assoc> = Vec::with_capacity(selection.len());

    for range in selection.iter() {
        if !range.is_empty() {
            assoc_per_cursor.push(Assoc::After);
            continue;
        }
        let cursor = range.head;
        let edit = if closing_slash {
            close_after_slash(text, cursor, syntax)
        } else {
            close_after_gt(text, cursor, syntax)
        };
        if let Some((from, to, insert, assoc)) = edit {
            changes.push((from, to, Some(insert)));
            assoc_per_cursor.push(assoc);
        } else {
            assoc_per_cursor.push(Assoc::After);
        }
    }
    if changes.is_empty() {
        return None;
    }
    let change_set = ChangeSet::from_changes(text.len_chars(), changes);
    let ranges = selection
        .ranges()
        .iter()
        .zip(assoc_per_cursor)
        .map(|(range, assoc)| Cursor::point(change_set.map_pos(range.head, assoc)))
        .collect();
    Some(
        Transaction::new(change_set)
            .with_selection(Selection::new(ranges, selection.primary_index())),
    )
}

fn close_after_gt(
    text: &Rope,
    cursor: usize,
    syntax: &Syntax,
) -> Option<(usize, usize, String, Assoc)> {
    let gt_char = cursor.checked_sub(1)?;
    if gt_char >= text.len_chars() || text.char(gt_char) != '>' {
        return None;
    }
    let gt_byte = text.char_to_byte(gt_char);
    let (tag_syntax, active_tree, _) = context_at(syntax, gt_byte, false)?;
    if tag_syntax == TagSyntax::Jsx
        && active_tree.is_some_and(|tree| jsx_gt_is_rejected_by_tree(tree, gt_byte))
    {
        return None;
    }
    let (lt_char, name) = active_tree
        .and_then(|tree| tree_opening_tag_at(tree, text, gt_byte))
        .filter(|(lt, name)| {
            // Confirm `>` wasn't preceded by `/` and the tag is not an HTML void element.
            *lt < gt_char
                && text.char(gt_char - 1) != '/'
                && (!name.is_empty() || tag_syntax == TagSyntax::Jsx)
        })
        .or_else(|| opening_tag_before_gt(text, gt_char, tag_syntax))?;

    if !name.is_empty() && is_void_tag(&name, tag_syntax) {
        return None;
    }
    if tag_already_closed(text, lt_char, gt_char, &name, tag_syntax, active_tree) {
        return None;
    }
    Some((cursor, cursor, format!("</{name}>"), Assoc::Before))
}

fn close_after_slash(
    text: &Rope,
    cursor: usize,
    syntax: &Syntax,
) -> Option<(usize, usize, String, Assoc)> {
    let slash_char = cursor.checked_sub(1)?;
    let lt_char = slash_char.checked_sub(1)?;
    if slash_char >= text.len_chars() || text.char(slash_char) != '/' || text.char(lt_char) != '<' {
        return None;
    }
    // Don't complete if a tag name is already right after `</` (e.g. turning `<|div>` into `</div|>`).
    if cursor < text.len_chars() && text.char(cursor).is_ascii_alphanumeric() {
        return None;
    }
    let lt_byte = text.char_to_byte(lt_char);
    let (tag_syntax, active_tree, _) = context_at(syntax, lt_byte, true)?;
    if tag_syntax == TagSyntax::Html && inside_html_comment_text(text, lt_char) {
        return None;
    }
    let name = nearest_unclosed_tag(text, lt_char, slash_char, tag_syntax, active_tree)?;
    // If `>` is already right after the cursor (`</|>`), replace it so the caret lands after `>`.
    let has_gt = cursor < text.len_chars() && text.char(cursor) == '>';
    let to = if has_gt { cursor + 1 } else { cursor };
    Some((cursor, to, format!("{name}>"), Assoc::After))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tag_close::implementations::scanning::HTML_VOID_ELEMENTS;
    use flux_core::{Document, EditKind, edit};
    use flux_syntax::{GrammarSource, LanguageConfig, Precedence, language_by_name};

    fn parse_syntax(lang_name: &str, text: &Rope) -> Syntax {
        flux_syntax::standard::register();
        let lang = language_by_name(lang_name).expect("standard language");
        let mut syntax = Syntax::new(lang);
        if let Some(job) = syntax.parse_job(text) {
            syntax.finish(job.run());
        }
        syntax
    }

    fn html_syntax(lang_name: &str) -> Syntax {
        flux_syntax::register(
            &format!("test.tag_close.{lang_name}"),
            vec![LanguageConfig {
                name: lang_name.into(),
                display_name: lang_name.into(),
                extensions: vec![lang_name.into()],
                file_names: Vec::new(),
                file_patterns: Vec::new(),
                aliases: Vec::new(),
                grammar: GrammarSource::Builtin("missing-in-unit-test".into()),
                highlights: String::new(),
                injections: String::new(),
                precedence: Precedence::LastPattern,
            }],
        );
        Syntax::new(language_by_name(lang_name).unwrap())
    }

    /// Simulates typing `typed` into `doc` at `cursor`, updating `syntax`, and running
    /// `auto_close` (mirroring `Editor::replace_text_in_range`).
    fn type_with_auto_close(
        doc: &mut Document,
        syntax: &mut Syntax,
        typed: &str,
        reparse: bool,
    ) -> bool {
        let tx = edit::insert_text(doc.text(), doc.selection(), typed);
        if let Some(change) = doc.apply(tx, EditKind::Insert) {
            syntax.edit(&change.old_text, &change.changes);
            if reparse && let Some(job) = syntax.parse_job(doc.text()) {
                syntax.finish(job.run());
            }
        }
        if let Some(close_tx) = auto_close(doc.text(), doc.selection(), typed, Some(syntax)) {
            if let Some(change) = doc.apply(close_tx, EditKind::Other) {
                syntax.edit(&change.old_text, &change.changes);
                if reparse && let Some(job) = syntax.parse_job(doc.text()) {
                    syntax.finish(job.run());
                }
            }
            return true;
        }
        false
    }

    fn run_tsx(initial: &str, cursor: usize, typed: &str) -> (String, usize, bool) {
        let mut doc = Document::from_text(initial);
        doc.set_selection(Selection::point(cursor));
        let mut syntax = parse_syntax("tsx", doc.text());
        let closed = type_with_auto_close(&mut doc, &mut syntax, typed, true);
        (
            doc.text().to_string(),
            doc.selection().primary().head,
            closed,
        )
    }

    fn run_html(lang: &str, initial: &str, cursor: usize, typed: &str) -> (String, usize, bool) {
        let mut doc = Document::from_text(initial);
        doc.set_selection(Selection::point(cursor));
        let mut syntax = html_syntax(lang);
        let closed = type_with_auto_close(&mut doc, &mut syntax, typed, false);
        (
            doc.text().to_string(),
            doc.selection().primary().head,
            closed,
        )
    }

    #[test]
    fn closes_opening_tags_and_completes_slash_in_tsx_with_real_tree_sitter() {
        // Basic JSX tag: `<div>|</div>`.
        let (text, caret, closed) = run_tsx("const a = <div", 14, ">");
        assert!(closed);
        assert_eq!(text, "const a = <div></div>");
        assert_eq!(caret, 15);

        // Component with attributes and arrow expression containing `>`: `<Button onClick={() => x > 1}>|</Button>`.
        let src = "const a = <Button onClick={() => x > 1}";
        let (text, caret, closed) = run_tsx(src, src.len(), ">");
        assert!(closed);
        assert_eq!(text, "const a = <Button onClick={() => x > 1}></Button>");
        assert_eq!(caret, src.len() + 1);

        // Member component `<Foo.Bar>`.
        let (text, caret, closed) = run_tsx("const a = <Foo.Bar", 18, ">");
        assert!(closed);
        assert_eq!(text, "const a = <Foo.Bar></Foo.Bar>");
        assert_eq!(caret, 19);

        // PascalCase component `<Link>` closes, while lowercase HTML void `<input>` does not.
        let (text, _, closed) = run_tsx("const a = <Link to=\"/\"", 22, ">");
        assert!(closed);
        assert_eq!(text, "const a = <Link to=\"/\"></Link>");
        let (text, _, closed) = run_tsx("const a = <input type=\"text\"", 28, ">");
        assert!(!closed);
        assert_eq!(text, "const a = <input type=\"text\">");

        // Typing `</` completes the nearest unclosed JSX tag.
        let src = "const a = <div><span>hello <";
        let (text, caret, closed) = run_tsx(src, src.len(), "/");
        assert!(closed);
        assert_eq!(text, "const a = <div><span>hello </span>");
        assert_eq!(caret, text.len());
    }

    #[test]
    fn skips_non_tag_constructs_strings_comments_and_typescript_generics() {
        // Self-closing `/>`.
        let (text, _, closed) = run_tsx("const a = <div /", 16, ">");
        assert!(!closed);
        assert_eq!(text, "const a = <div />");

        // Already closed tag (user retyped `>`).
        let (text, _, closed) = run_tsx("const a = <div</div>;", 14, ">");
        assert!(!closed);
        assert_eq!(text, "const a = <div></div>;");

        // Nested same-name tag DOES close because outer `<div>` owns the existing `</div>`.
        let src = "const a = (\n  <div>\n    <div\n  </div>\n);";
        let (text, caret, closed) = run_tsx(src, 28, ">");
        assert!(closed);
        assert_eq!(text, "const a = (\n  <div>\n    <div></div>\n  </div>\n);");
        assert_eq!(caret, 29);

        // TypeScript generics & type parameters inside TSX.
        let (text, _, closed) = run_tsx("const a: Array<number", 21, ">");
        assert!(!closed);
        assert_eq!(text, "const a: Array<number>");
        let (text, _, closed) = run_tsx("function f<T", 12, ">");
        assert!(!closed);
        assert_eq!(text, "function f<T>");

        // Binary comparison and arrow function.
        let (text, _, closed) = run_tsx("const ok = a < b && c ", 22, ">");
        assert!(!closed);
        assert_eq!(text, "const ok = a < b && c >");
        let (text, _, closed) = run_tsx("const f = () =", 14, ">");
        assert!(!closed);
        assert_eq!(text, "const f = () =>");

        // Inside string literal and comment.
        let (text, _, closed) = run_tsx("const s = \"<div\";", 15, ">");
        assert!(!closed);
        assert_eq!(text, "const s = \"<div>\";");
        let (text, _, closed) = run_tsx("// <div", 7, ">");
        assert!(!closed);
        assert_eq!(text, "// <div>");

        // Plain TypeScript (.ts) never auto-closes tags.
        let mut doc = Document::from_text("const a = <div");
        doc.set_selection(Selection::point(14));
        let mut ts_syntax = parse_syntax("typescript", doc.text());
        assert!(!type_with_auto_close(&mut doc, &mut ts_syntax, ">", true));
        assert_eq!(doc.text(), "const a = <div>");
    }

    #[test]
    fn html_vue_svelte_astro_angular_void_elements_and_undo() {
        for lang in ["html", "vue", "svelte", "astro", "angular"] {
            let (text, caret, closed) = run_html(lang, "<div class=\"a\"", 14, ">");
            assert!(closed, "{lang}");
            assert_eq!(text, "<div class=\"a\"></div>", "{lang}");
            assert_eq!(caret, 15, "{lang}");

            // Every HTML5 void element is skipped.
            for void in HTML_VOID_ELEMENTS {
                let input = format!("<{void}");
                let (_, _, closed) = run_html(lang, &input, input.len(), ">");
                assert!(!closed, "{lang} void <{void}> must not close");
            }

            // `</` completes nearest unclosed tag and skips already-closed tags.
            let src = "<div><section><";
            let (text, caret, closed) = run_html(lang, src, src.len(), "/");
            assert!(closed, "{lang}");
            assert_eq!(text, "<div><section></section>", "{lang}");
            assert_eq!(caret, text.len(), "{lang}");

            let closed_src = "<div>\n  <\n</div>";
            let (_, _, closed) = run_html(lang, closed_src, 9, "/");
            assert!(!closed, "{lang} already-closed <div> must not double-close");

            // Unclosed inner tag inside an already-closed ancestor DOES complete on `</`.
            let inner_src = "<article>\n  <header>\n    <\n</article>\n";
            let (text, caret, closed) = run_html(lang, inner_src, 26, "/");
            assert!(
                closed,
                "{lang} unclosed <header> inside <article> must complete"
            );
            assert_eq!(
                text, "<article>\n  <header>\n    </header>\n</article>\n",
                "{lang}"
            );
            assert_eq!(caret, 34, "{lang}");
        }

        // Inside HTML comment or quoted attribute value: must not close.
        let (text, _, closed) = run_html("html", "<!-- <div -->", 9, ">");
        assert!(!closed);
        assert_eq!(text, "<!-- <div> -->");
        let (text, _, closed) = run_html("html", "<div title=\"<span\">", 17, ">");
        assert!(!closed);
        assert_eq!(text, "<div title=\"<span>\">");

        // Emmet `ul>` (no opening `<`) does not trigger tag auto-close.
        let (text, _, closed) = run_html("html", "ul", 2, ">");
        assert!(!closed);
        assert_eq!(text, "ul>");

        // Undo removes the auto-inserted `</div>` first, keeping `<div>|`.
        let mut doc = Document::from_text("");
        let mut syntax = html_syntax("html");
        for ch in ["<", "d", "i", "v", ">"] {
            type_with_auto_close(&mut doc, &mut syntax, ch, false);
        }
        assert_eq!(doc.text(), "<div></div>");
        assert_eq!(doc.selection().primary().head, 5);
        doc.undo();
        assert_eq!(doc.text(), "<div>");
        assert_eq!(doc.selection().primary().head, 5);
        doc.undo();
        assert_eq!(doc.text(), "");
    }

    #[test]
    fn multicursor_paste_fragments_and_script_style_bodies() {
        // Multi-cursor: two opening tags closed at once, both carets stay inside their tags.
        let mut doc = Document::from_text("<div\n<span");
        doc.set_selection(Selection::new(vec![Cursor::point(4), Cursor::point(10)], 0));
        let mut syntax = html_syntax("html");
        assert!(type_with_auto_close(&mut doc, &mut syntax, ">", false));
        assert_eq!(doc.text(), "<div></div>\n<span></span>");
        assert_eq!(
            doc.selection().ranges(),
            &[Cursor::point(5), Cursor::point(18)]
        );

        // Existing `>` after `</`: `<div><|>` + `/` -> `<div></div>|` (no duplicate `>`).
        let (text, caret, closed) = run_html("html", "<div><>", 6, "/");
        assert!(closed);
        assert_eq!(text, "<div></div>");
        assert_eq!(caret, text.len());

        // Multi-character paste never triggers auto-close.
        let rope = Rope::from_str("<div>");
        assert!(auto_close(&rope, &Selection::point(5), "<div>", Some(&syntax)).is_none());

        // JSX fragment `<>` closes in JSX/TSX, not in HTML.
        let (text, caret, closed) = run_tsx("const f = <", 11, ">");
        assert!(closed);
        assert_eq!(text, "const f = <></>");
        assert_eq!(caret, 12);
        let (text, _, closed) = run_html("html", "<", 1, ">");
        assert!(!closed);
        assert_eq!(text, "<>");

        // `<script>` closes itself, comparisons inside `<script>` do not, and `</` closes `<script>`.
        let (text, caret, closed) = run_html("vue", "<script", 7, ">");
        assert!(closed);
        assert_eq!(text, "<script></script>");
        assert_eq!(caret, 8);
        let src = "<script>\nif (a<b && c";
        let (text, _, closed) = run_html("vue", src, src.len(), ">");
        assert!(!closed);
        assert_eq!(text, "<script>\nif (a<b && c>");
        let src = "<script>\nconst x = 1;\n<";
        let (text, caret, closed) = run_html("vue", src, src.len(), "/");
        assert!(closed);
        assert_eq!(text, "<script>\nconst x = 1;\n</script>");
        assert_eq!(caret, text.len());
    }
}
