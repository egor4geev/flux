//! Tree-sitter context checks: grammar table, active injection layer, comments, strings,
//! scripts/styles, and JSX vs expression/generic disambiguation.

use flux_syntax::tree_sitter::{Node, Tree};
use flux_syntax::{Language, Syntax};

use crate::model::tag_close::TagSyntax;

/// Maps a registered tree-sitter language to its tag-closing syntax, without requiring a plugin
/// API change.
pub(in crate::model::tag_close) fn tag_syntax_for_language(
    language: &Language,
) -> Option<TagSyntax> {
    match language.name() {
        "html" | "vue" | "svelte" | "astro" | "angular" => Some(TagSyntax::Html),
        "tsx" | "jsx" | "javascript" => Some(TagSyntax::Jsx),
        _ => None,
    }
}

/// Resolves the tag syntax and tree-sitter trees at `probe_byte` for a `>` or `</` trigger.
///
/// Returns `None` if the active language does not support tag auto-closing or if `probe_byte`
/// lies inside a comment, string, attribute value, frontmatter, interpolation, or non-markup body.
pub(in crate::model::tag_close) fn context_at(
    syntax: &Syntax,
    probe_byte: usize,
    closing_slash: bool,
) -> Option<(TagSyntax, Option<&Tree>, Option<&Tree>)> {
    let host_lang = syntax.language();
    let host_tree = syntax.tree();
    let host_syntax = tag_syntax_for_language(host_lang);
    let (layer_lang, layer_tree) = syntax.tree_at(probe_byte);
    let in_injection = !std::ptr::eq(layer_lang.as_ref(), host_lang.as_ref());

    if in_injection {
        if let Some(tree) = layer_tree
            && inside_forbidden_node(tree, probe_byte, false)
        {
            return None;
        }
        // Inside an HTML `<script>` / `<style>` body: typing `</` should still close `<script>` or
        // `<style>` in the host template when the layer is not closing a JSX tag of its own.
        if closing_slash
            && host_syntax == Some(TagSyntax::Html)
            && host_tree.is_some_and(|t| inside_raw_host_element(t, probe_byte))
        {
            return Some((TagSyntax::Html, host_tree, host_tree));
        }
        let layer_syntax = tag_syntax_for_language(layer_lang)?;
        // Plain `<script>` in HTML/Vue/Svelte injects `javascript`, where `if (a < b && c > d)` is
        // common; disallow JSX closing inside HTML `<script>` unless the script explicitly chose
        // `jsx` or `tsx`.
        if host_syntax == Some(TagSyntax::Html) && layer_lang.name() == "javascript" {
            return None;
        }
        return Some((layer_syntax, layer_tree, host_tree));
    }

    let tag_syntax = host_syntax?;
    if let Some(tree) = host_tree {
        if inside_forbidden_node(tree, probe_byte, closing_slash) {
            return None;
        }
        // In HTML-like templates, never auto-close `>` inside `<script>` / `<style>` bodies even
        // before the injection layer finishes parsing.
        if !closing_slash
            && tag_syntax == TagSyntax::Html
            && inside_raw_host_element(tree, probe_byte)
        {
            return None;
        }
    }
    Some((tag_syntax, host_tree, host_tree))
}

/// Whether `byte` falls inside a comment, string, regex, frontmatter, or template expression
/// according to `tree`.
pub(in crate::model::tag_close) fn inside_forbidden_node(
    tree: &Tree,
    byte: usize,
    closing_slash: bool,
) -> bool {
    let root = tree.root_node();
    let Some(mut node) = root.descendant_for_byte_range(byte, byte) else {
        return false;
    };
    loop {
        if is_forbidden_kind(node.kind(), closing_slash) && strictly_inside_or_unclosed(node, byte)
        {
            return true;
        }
        let Some(parent) = node.parent() else {
            break;
        };
        node = parent;
    }
    false
}

/// Whether `byte` lies inside the raw text body of a `<script>` or `<style>` element (outside its
/// opening `start_tag` and closing `end_tag`).
fn inside_raw_host_element(tree: &Tree, byte: usize) -> bool {
    let root = tree.root_node();
    let Some(mut node) = root.descendant_for_byte_range(byte, byte) else {
        return false;
    };
    loop {
        match node.kind() {
            "raw_text" | "svelte_raw_text" => {
                return node.start_byte() <= byte && byte <= node.end_byte();
            }
            "start_tag" | "end_tag" | "self_closing_tag" => return false,
            "script_element" | "style_element" => {
                // Only after the opening `start_tag` ends (not while typing `<script>` itself).
                let start_end = node
                    .child(0)
                    .filter(|c| c.kind() == "start_tag")
                    .map_or(node.end_byte(), |c| c.end_byte());
                return byte >= start_end && byte < node.end_byte();
            }
            _ => {}
        }
        let Some(parent) = node.parent() else {
            return false;
        };
        node = parent;
    }
}

/// In JSX/TSX, verifies that `tree` does not parse `gt_byte` as a non-JSX construct (comparison,
/// generic type argument/parameter, arrow function, self-closing tag, or closing tag).
pub(in crate::model::tag_close) fn jsx_gt_is_rejected_by_tree(tree: &Tree, gt_byte: usize) -> bool {
    let root = tree.root_node();
    let Some(mut node) = root.descendant_for_byte_range(gt_byte, gt_byte) else {
        return false;
    };
    loop {
        match node.kind() {
            "jsx_opening_element" => return false,
            "binary_expression"
            | "type_arguments"
            | "type_parameters"
            | "arrow_function"
            | "jsx_self_closing_element"
            | "jsx_closing_element" => return true,
            _ => {}
        }
        let Some(parent) = node.parent() else {
            break;
        };
        node = parent;
    }
    false
}

/// Extracts the tag name from a freshly parsed `jsx_opening_element` or `start_tag` ending at
/// `gt_byte + 1`, if present in `tree`.
pub(in crate::model::tag_close) fn tree_opening_tag_at(
    tree: &Tree,
    text: &flux_core::Rope,
    gt_byte: usize,
) -> Option<(usize, String)> {
    let root = tree.root_node();
    let mut node = root.descendant_for_byte_range(gt_byte, gt_byte)?;
    loop {
        if matches!(node.kind(), "jsx_opening_element" | "start_tag")
            && node.end_byte() == gt_byte + 1
        {
            let name_node = node.child_by_field_name("name").or_else(|| {
                (0..node.child_count())
                    .filter_map(|i| node.child(i))
                    .find(|c| c.kind() == "tag_name")
            });
            let start_char = text.byte_to_char(node.start_byte().min(text.len_bytes()));
            let name = match name_node {
                Some(n) if n.end_byte() <= text.len_bytes() => {
                    let s = text.byte_to_char(n.start_byte());
                    let e = text.byte_to_char(n.end_byte());
                    text.slice(s..e).to_string()
                }
                _ => String::new(),
            };
            return Some((start_char, name));
        }
        let Some(parent) = node.parent() else {
            break;
        };
        node = parent;
    }
    None
}

/// Whether a byte offset inside `tree` belongs to a comment or string node (used by the tag
/// scanner to skip tags inside comments and string literals).
pub(in crate::model::tag_close) fn byte_is_comment_or_string(tree: &Tree, byte: usize) -> bool {
    let root = tree.root_node();
    let Some(mut node) = root.descendant_for_byte_range(byte, byte) else {
        return false;
    };
    loop {
        if matches!(
            node.kind(),
            "comment"
                | "html_comment"
                | "line_comment"
                | "block_comment"
                | "string"
                | "string_fragment"
                | "template_string"
                | "template_chars"
                | "quoted_attribute_value"
                | "attribute_backtick_string"
                | "regex"
                | "regex_pattern"
        ) && node.start_byte() <= byte
            && byte < node.end_byte()
        {
            return true;
        }
        let Some(parent) = node.parent() else {
            break;
        };
        node = parent;
    }
    false
}

fn is_forbidden_kind(kind: &str, closing_slash: bool) -> bool {
    matches!(
        kind,
        "comment"
            | "html_comment"
            | "line_comment"
            | "block_comment"
            | "string"
            | "string_fragment"
            | "template_string"
            | "template_chars"
            | "quoted_attribute_value"
            | "attribute_value"
            | "attribute_backtick_string"
            | "regex"
            | "regex_pattern"
            | "doctype"
            | "frontmatter"
            | "frontmatter_js_block"
            | "interpolation"
            | "html_interpolation"
            | "attribute_interpolation"
            | "attribute_js_expr"
    ) || (!closing_slash && matches!(kind, "raw_text" | "svelte_raw_text"))
}

fn strictly_inside_or_unclosed(node: Node, byte: usize) -> bool {
    if node.start_byte() >= byte {
        return false;
    }
    byte < node.end_byte() || node.has_error() || node.is_missing()
}
