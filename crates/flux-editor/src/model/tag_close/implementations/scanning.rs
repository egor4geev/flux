//! Tag parsing and balancing helpers: finding the opening tag before `>`, detecting HTML void
//! elements, checking whether a tag is already closed, and finding the nearest unclosed tag for
//! `</`.

use flux_core::Rope;
use flux_syntax::tree_sitter::Tree;

use crate::model::tag_close::TagSyntax;
use crate::model::tag_close::enums::tag_token::TagToken;
use crate::model::tag_close::implementations::syntax_context::byte_is_comment_or_string;

/// Maximum characters scanned backward from `>` to locate its opening `<`.
const MAX_OPEN_TAG_SCAN: usize = 4096;

/// Maximum characters scanned around the caret when balancing tags in large documents.
const MAX_BALANCE_WINDOW: usize = 32_768;

/// Standard HTML5 void elements that never take a closing tag.
pub(in crate::model::tag_close) const HTML_VOID_ELEMENTS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

/// Whether `name` is an HTML void element that must never be auto-closed.
///
/// In JSX/TSX only lowercase intrinsic elements (`<br>`, `<img>`, `<input>`) are void; PascalCase
/// components (`<Link>`, `<Input>`) are regular components and do get closed. The same distinction
/// applies to PascalCase components in Vue/Svelte/Astro/Angular while keeping `<br>` and `<BR>`
/// void in HTML.
pub(in crate::model::tag_close) fn is_void_tag(name: &str, syntax: TagSyntax) -> bool {
    match syntax {
        TagSyntax::Jsx => HTML_VOID_ELEMENTS.contains(&name),
        TagSyntax::Html => {
            let uniform_case = name.bytes().all(|b| !b.is_ascii_uppercase())
                || name.bytes().all(|b| !b.is_ascii_lowercase());
            uniform_case
                && HTML_VOID_ELEMENTS
                    .iter()
                    .any(|void| void.eq_ignore_ascii_case(name))
        }
    }
}

/// Whether two tag names match under `syntax` (ASCII case-insensitive in HTML, exact in JSX).
pub(in crate::model::tag_close) fn tag_names_match(a: &str, b: &str, syntax: TagSyntax) -> bool {
    match syntax {
        TagSyntax::Html => a.eq_ignore_ascii_case(b),
        TagSyntax::Jsx => a == b,
    }
}

/// Scans backward from the `>` at `gt_char` to find an opening tag `<name ...>`.
///
/// Returns `(lt_char, name)` or `None` for `/>`, `-->`, `?>`, `=>`, `</...>`, `<!...>`, `<?...>`,
/// unclosed quotes/braces, or non-tag text (`a > b`, emmet `ul>`).
pub(in crate::model::tag_close) fn opening_tag_before_gt(
    text: &Rope,
    gt_char: usize,
    syntax: TagSyntax,
) -> Option<(usize, String)> {
    if gt_char == 0 || text.char(gt_char) != '>' {
        return None;
    }
    let prev = text.char(gt_char - 1);
    if matches!(prev, '/' | '?' | '=') {
        return None;
    }
    if prev == '-' && gt_char >= 2 && text.char(gt_char - 2) == '-' {
        return None;
    }

    let floor = gt_char.saturating_sub(MAX_OPEN_TAG_SCAN);
    let lt_char = find_matching_lt(text, floor, gt_char)?;
    // JSX empty fragment `<>`: only valid in JSX when `<` is right before `>`.
    if lt_char + 1 == gt_char {
        return (syntax == TagSyntax::Jsx && jsx_lt_can_start_tag(text, lt_char))
            .then(|| (lt_char, String::new()));
    }
    let name = parse_opening_tag_name(text, lt_char, gt_char, syntax)?;
    if syntax == TagSyntax::Html
        && (inside_html_comment_text(text, lt_char) || inside_raw_html_element_text(text, lt_char))
    {
        return None;
    }
    if syntax == TagSyntax::Jsx && !jsx_lt_can_start_tag(text, lt_char) {
        return None;
    }
    Some((lt_char, name))
}

/// Fallback text check for `<script>` / `<style>` bodies when a WebAssembly parse tree is not
/// ready yet: returns true if an unclosed `<script>` or `<style>` opening tag precedes `pos`.
fn inside_raw_html_element_text(text: &Rope, pos: usize) -> bool {
    let start = pos.saturating_sub(MAX_BALANCE_WINDOW);
    let mut open_raw: Option<String> = None;
    let mut i = start;
    while i < pos {
        if text.char(i) != '<' {
            i += 1;
            continue;
        }
        if let Some(ref raw) = open_raw {
            if i + 1 < pos
                && text.char(i + 1) == '/'
                && let Some((name, next)) = parse_closing_tag_forward(text, i, pos, TagSyntax::Html)
                && name.eq_ignore_ascii_case(raw)
            {
                open_raw = None;
                i = next;
                continue;
            }
            i += 1;
            continue;
        }
        if let Some((name, self_closing, next)) =
            parse_opening_tag_forward(text, i, pos, TagSyntax::Html)
        {
            if !self_closing
                && (name.eq_ignore_ascii_case("script") || name.eq_ignore_ascii_case("style"))
            {
                open_raw = Some(name);
            }
            i = next;
            continue;
        }
        i += 1;
    }
    open_raw.is_some()
}

/// Fallback text check for HTML comments (`<!-- ...`) when a WebAssembly parse tree is not ready
/// yet: returns true if an unclosed `<!--` precedes `pos` within the scan window.
pub(in crate::model::tag_close) fn inside_html_comment_text(text: &Rope, pos: usize) -> bool {
    let start = pos.saturating_sub(MAX_OPEN_TAG_SCAN);
    let mut in_comment = false;
    let mut i = start;
    while i < pos {
        if !in_comment
            && i + 3 < pos
            && text.char(i) == '<'
            && text.char(i + 1) == '!'
            && text.char(i + 2) == '-'
            && text.char(i + 3) == '-'
        {
            in_comment = true;
            i += 4;
            continue;
        }
        if in_comment
            && i + 2 < pos
            && text.char(i) == '-'
            && text.char(i + 1) == '-'
            && text.char(i + 2) == '>'
        {
            in_comment = false;
            i += 3;
            continue;
        }
        i += 1;
    }
    in_comment
}

/// Walks backward from `gt_char` to find the `<` starting the opening tag, skipping balanced
/// quoted strings and `{...}` attribute expressions.
fn find_matching_lt(text: &Rope, floor: usize, gt_char: usize) -> Option<usize> {
    let mut i = gt_char;
    let mut quote: Option<char> = None;
    let mut brace_depth = 0usize;
    while i > floor {
        i -= 1;
        let c = text.char(i);
        if let Some(q) = quote {
            if c == q && (i == floor || text.char(i - 1) != '\\') {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' | '`' => quote = Some(c),
            '}' => brace_depth += 1,
            '{' => {
                if brace_depth == 0 {
                    return None;
                }
                brace_depth -= 1;
            }
            '>' if brace_depth == 0 => return None,
            '<' if brace_depth == 0 => return Some(i),
            _ => {}
        }
    }
    None
}

/// Validates `<name ...>` in `lt_char..gt_char` with a forward pass so unclosed quotes/braces and
/// malformed prefixes (`</`, `<!`, `<?`) are rejected.
fn parse_opening_tag_name(
    text: &Rope,
    lt_char: usize,
    gt_char: usize,
    syntax: TagSyntax,
) -> Option<String> {
    let first = text.char(lt_char + 1);
    let valid_start = match syntax {
        TagSyntax::Html => first.is_ascii_alphabetic(),
        TagSyntax::Jsx => first.is_ascii_alphabetic() || matches!(first, '_' | '$'),
    };
    if !valid_start {
        return None;
    }
    let mut end = lt_char + 2;
    while end < gt_char && is_tag_name_char(text.char(end), syntax) {
        end += 1;
    }
    let name = text.slice(lt_char + 1..end).to_string();
    if name.ends_with('.') || name.ends_with(':') {
        return None;
    }
    // After the tag name must come `>` directly or whitespace (for attributes).
    if end < gt_char && !text.char(end).is_whitespace() {
        return None;
    }
    // Forward check for balanced quotes and `{...}` in attributes (rejects `<div a="foo>`).
    if !attributes_balanced(text, end, gt_char) {
        return None;
    }
    Some(name)
}

fn is_tag_name_char(c: char, syntax: TagSyntax) -> bool {
    match syntax {
        TagSyntax::Html => c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'),
        TagSyntax::Jsx => c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.' | '$'),
    }
}

fn attributes_balanced(text: &Rope, start: usize, end: usize) -> bool {
    let mut quote: Option<char> = None;
    let mut brace_depth = 0usize;
    let mut i = start;
    while i < end {
        let c = text.char(i);
        if let Some(q) = quote {
            if c == '\\' && i + 1 < end && brace_depth > 0 {
                i += 2;
                continue;
            }
            if c == q {
                quote = None;
            }
        } else {
            match c {
                '"' | '\'' => quote = Some(c),
                '`' if brace_depth > 0 => quote = Some(c),
                '{' => brace_depth += 1,
                '}' => {
                    if brace_depth == 0 {
                        return false;
                    }
                    brace_depth -= 1;
                }
                '<' if brace_depth == 0 => return false,
                _ => {}
            }
        }
        i += 1;
    }
    quote.is_none() && brace_depth == 0
}

/// Heuristic guard in JSX when the tree is in an `ERROR` state: rejects `<` preceded directly by
/// an expression or identifier (such as `foo<T>` or `a < b >`).
fn jsx_lt_can_start_tag(text: &Rope, lt_char: usize) -> bool {
    let mut i = lt_char;
    while i > 0 && text.char(i - 1).is_whitespace() {
        i -= 1;
    }
    if i == 0 {
        return true;
    }
    let prev = text.char(i - 1);
    if matches!(
        prev,
        '(' | '[' | '{' | '=' | ',' | '?' | ':' | '>' | ';' | '!' | '&' | '|'
    ) {
        return true;
    }
    // Keywords that can precede a JSX expression (`return <div>`, `case <div>`, `yield <div>`).
    if prev.is_ascii_alphabetic() {
        let mut word_start = i - 1;
        while word_start > 0 && text.char(word_start - 1).is_ascii_alphanumeric() {
            word_start -= 1;
        }
        let word = text.slice(word_start..i);
        return matches!(
            word.as_str(),
            Some("return" | "yield" | "await" | "case" | "default" | "else" | "throw")
        );
    }
    false
}

/// Whether the opening tag `<name>` at `lt_char..=gt_char` already has a matching closing tag.
pub(in crate::model::tag_close) fn tag_already_closed(
    text: &Rope,
    lt_char: usize,
    gt_char: usize,
    name: &str,
    syntax: TagSyntax,
    tree: Option<&Tree>,
) -> bool {
    // Immediate `</name>` right after `>` on the same line (user retyped `>` of `<div></div>`).
    if immediate_closing_tag(text, gt_char + 1, name, syntax) {
        return true;
    }
    let start = lt_char.saturating_sub(MAX_BALANCE_WINDOW);
    let end = (gt_char + 1 + MAX_BALANCE_WINDOW).min(text.len_chars());
    let mut stack: Vec<(String, usize)> = Vec::new();
    let mut ours_abandoned = false;
    for token in scan_tag_tokens(text, start, end, syntax, tree) {
        match token {
            TagToken::Open {
                name: open_name,
                lt,
            } => stack.push((open_name, lt)),
            TagToken::Close {
                name: close_name, ..
            } => {
                if let Some(pos) = stack
                    .iter()
                    .rposition(|(open, _)| tag_names_match(open, &close_name, syntax))
                {
                    if stack[pos + 1..].iter().any(|(_, lt)| *lt == lt_char) {
                        ours_abandoned = true;
                    }
                    stack.truncate(pos);
                }
            }
        }
    }
    if ours_abandoned {
        return false;
    }
    // If no unclosed `<name>` remains in the window, our tag is balanced (already closed).
    !stack
        .iter()
        .any(|(open, _)| tag_names_match(open, name, syntax))
}

/// Finds the nearest unclosed tag name before `</` at `lt_char` (only if that tag still lacks a
/// closing tag after `slash_char`).
pub(in crate::model::tag_close) fn nearest_unclosed_tag(
    text: &Rope,
    lt_char: usize,
    slash_char: usize,
    syntax: TagSyntax,
    tree: Option<&Tree>,
) -> Option<String> {
    let start = lt_char.saturating_sub(MAX_BALANCE_WINDOW);
    let end = (slash_char + 1 + MAX_BALANCE_WINDOW).min(text.len_chars());
    let mut before: Vec<String> = Vec::new();
    for token in scan_tag_tokens(text, start, lt_char, syntax, tree) {
        match token {
            TagToken::Open { name, .. } => before.push(name),
            TagToken::Close { name, .. } => {
                if let Some(pos) = before
                    .iter()
                    .rposition(|open| tag_names_match(open, &name, syntax))
                {
                    before.truncate(pos);
                }
            }
        }
    }
    let candidate = before.last()?.clone();
    let candidate_depth = before.len() - 1;
    // Simulate the rest of the window after `</` to verify `candidate` is genuinely still unclosed.
    let mut after = before;
    for token in scan_tag_tokens(text, slash_char + 1, end, syntax, tree) {
        match token {
            TagToken::Open { name, .. } => after.push(name),
            TagToken::Close { name, .. } => {
                if let Some(pos) = after
                    .iter()
                    .rposition(|open| tag_names_match(open, &name, syntax))
                {
                    // An outer ancestor closed before `candidate` ever got its own closing tag.
                    if pos < candidate_depth && after.len() > candidate_depth {
                        return Some(candidate);
                    }
                    after.truncate(pos);
                }
            }
        }
    }
    after
        .iter()
        .any(|open| tag_names_match(open, &candidate, syntax))
        .then_some(candidate)
}

fn immediate_closing_tag(text: &Rope, pos: usize, name: &str, syntax: TagSyntax) -> bool {
    let len = text.len_chars();
    let mut i = pos;
    while i < len && matches!(text.char(i), ' ' | '\t') {
        i += 1;
    }
    if i + 2 > len || text.char(i) != '<' || text.char(i + 1) != '/' {
        return false;
    }
    let name_start = i + 2;
    let name_len = name.chars().count();
    let name_end = name_start + name_len;
    if name_end >= len {
        return false;
    }
    let found = text.slice(name_start..name_end).to_string();
    tag_names_match(&found, name, syntax) && text.char(name_end) == '>'
}

/// Lightweight tag tokenizer over `start..end` that skips HTML comments, raw `<script>`/`<style>`
/// bodies, quoted attribute values, and tree-sitter comment/string regions.
fn scan_tag_tokens(
    text: &Rope,
    start: usize,
    end: usize,
    syntax: TagSyntax,
    tree: Option<&Tree>,
) -> Vec<TagToken> {
    let mut tokens = Vec::new();
    let mut i = start;
    while i < end {
        if text.char(i) != '<' {
            i += 1;
            continue;
        }
        if let Some(tree) = tree {
            let byte = text.char_to_byte(i);
            if byte_is_comment_or_string(tree, byte) {
                i += 1;
                continue;
            }
        }
        // Skip HTML comments `<!-- ... -->`.
        if i + 3 < end
            && text.char(i + 1) == '!'
            && text.char(i + 2) == '-'
            && text.char(i + 3) == '-'
        {
            i = skip_html_comment(text, i + 4, end);
            continue;
        }
        // Closing tag `</name>`.
        if i + 1 < end && text.char(i + 1) == '/' {
            if let Some((name, next)) = parse_closing_tag_forward(text, i, end, syntax) {
                tokens.push(TagToken::Close { name });
                i = next;
                continue;
            }
            i += 2;
            continue;
        }
        // Opening tag `<name ...>` (or JSX fragment `<>`).
        if let Some((name, self_closing, next)) = parse_opening_tag_forward(text, i, end, syntax) {
            if !self_closing && !is_void_tag(&name, syntax) {
                let raw_html = syntax == TagSyntax::Html
                    && (name.eq_ignore_ascii_case("script") || name.eq_ignore_ascii_case("style"));
                tokens.push(TagToken::Open {
                    name: name.clone(),
                    lt: i,
                });
                if raw_html {
                    i = skip_raw_element_body(text, next, end, &name);
                    continue;
                }
            }
            i = next;
            continue;
        }
        i += 1;
    }
    tokens
}

fn skip_html_comment(text: &Rope, mut i: usize, end: usize) -> usize {
    while i + 2 < end {
        if text.char(i) == '-' && text.char(i + 1) == '-' && text.char(i + 2) == '>' {
            return i + 3;
        }
        i += 1;
    }
    end
}

fn skip_raw_element_body(text: &Rope, mut i: usize, end: usize, tag: &str) -> usize {
    let tag_len = tag.len();
    while i + 2 + tag_len < end {
        if text.char(i) == '<' && text.char(i + 1) == '/' {
            let candidate = text.slice(i + 2..i + 2 + tag_len).to_string();
            if candidate.eq_ignore_ascii_case(tag) {
                return i;
            }
        }
        i += 1;
    }
    end
}

fn parse_closing_tag_forward(
    text: &Rope,
    lt: usize,
    end: usize,
    syntax: TagSyntax,
) -> Option<(String, usize)> {
    let mut i = lt + 2;
    if i < end && text.char(i) == '>' {
        return (syntax == TagSyntax::Jsx).then(|| (String::new(), i + 1));
    }
    let name_start = i;
    while i < end && is_tag_name_char(text.char(i), syntax) {
        i += 1;
    }
    if i == name_start {
        return None;
    }
    let name = text.slice(name_start..i).to_string();
    while i < end && text.char(i).is_whitespace() {
        i += 1;
    }
    (i < end && text.char(i) == '>').then_some((name, i + 1))
}

fn parse_opening_tag_forward(
    text: &Rope,
    lt: usize,
    end: usize,
    syntax: TagSyntax,
) -> Option<(String, bool, usize)> {
    let next = lt + 1;
    if next >= end {
        return None;
    }
    if syntax == TagSyntax::Jsx && text.char(next) == '>' && jsx_lt_can_start_tag(text, lt) {
        return Some((String::new(), false, next + 1));
    }
    let first = text.char(next);
    let valid_start = match syntax {
        TagSyntax::Html => first.is_ascii_alphabetic(),
        TagSyntax::Jsx => first.is_ascii_alphabetic() || matches!(first, '_' | '$'),
    };
    if !valid_start {
        return None;
    }
    let mut i = next + 1;
    while i < end && is_tag_name_char(text.char(i), syntax) {
        i += 1;
    }
    let name = text.slice(next..i).to_string();
    if name.ends_with('.') || name.ends_with(':') {
        return None;
    }
    if i < end && !text.char(i).is_whitespace() && !matches!(text.char(i), '>' | '/') {
        return None;
    }
    if syntax == TagSyntax::Jsx && !jsx_lt_can_start_tag(text, lt) {
        return None;
    }
    let limit = end.min(lt + MAX_OPEN_TAG_SCAN);
    let mut quote: Option<char> = None;
    let mut brace_depth = 0usize;
    while i < limit {
        let c = text.char(i);
        if let Some(q) = quote {
            if c == '\\' && i + 1 < limit && brace_depth > 0 {
                i += 2;
                continue;
            }
            if c == q {
                quote = None;
            }
        } else {
            match c {
                '"' | '\'' => quote = Some(c),
                '`' if brace_depth > 0 => quote = Some(c),
                '{' => brace_depth += 1,
                '}' => brace_depth = brace_depth.saturating_sub(1),
                '<' if brace_depth == 0 => return None,
                '>' if brace_depth == 0 => {
                    let self_closing = i > lt + 1 && text.char(i - 1) == '/';
                    return Some((name, self_closing, i + 1));
                }
                _ => {}
            }
        }
        i += 1;
    }
    None
}
