use flux_core::Rope;
use flux_core::text::{line_end, line_start};
use flux_syntax::Syntax;

/// Whether a non-blank line in JSX/TSX sits inside JSX markup children (and NOT inside a `{…}`
/// expression or an opening/self-closing tag's attribute list). Such lines use `{/* … */}` on `⌘/`.
pub(in crate::model::comment) fn is_jsx_markup_line(
    text: &Rope,
    line: usize,
    language: Option<&str>,
    syntax: Option<&Syntax>,
) -> bool {
    if !matches!(language, Some("jsx" | "tsx" | "javascript")) {
        return false;
    }
    let Some(syntax) = syntax else {
        return false;
    };
    let start = line_start(text, line);
    let end = line_end(text, line);
    let ws = text
        .slice(start..end)
        .chars()
        .take_while(|&c| c == ' ' || c == '\t')
        .count();
    let content_char = start + ws;
    if content_char >= end {
        return false;
    }
    let byte = text.char_to_byte(content_char);
    let (layer_lang, Some(tree)) = syntax.tree_at(byte) else {
        return false;
    };
    if !matches!(layer_lang.name(), "jsx" | "tsx" | "javascript") {
        return false;
    }
    let Some(mut node) = tree.root_node().descendant_for_byte_range(byte, byte) else {
        return false;
    };
    // On a closing tag line (`</div>` / `</>`), check whether the element itself sits inside an
    // enclosing JSX element rather than treating its own body as enclosing markup.
    let mut skip_owning_element = false;
    loop {
        match node.kind() {
            "jsx_closing_element" | "jsx_closing_fragment" if node.start_byte() == byte => {
                skip_owning_element = true;
            }
            "jsx_expression" if node.start_byte() < byte => return false,
            "jsx_opening_element" | "jsx_self_closing_element" if node.start_byte() < byte => {
                return false;
            }
            "jsx_element" | "jsx_fragment" if node.start_byte() < byte => {
                if skip_owning_element {
                    skip_owning_element = false;
                } else {
                    return true;
                }
            }
            _ => {}
        }
        let Some(parent) = node.parent() else {
            return false;
        };
        node = parent;
    }
}
