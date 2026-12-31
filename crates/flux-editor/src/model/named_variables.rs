//! Where a function names its variables: a debugger shows next to the code what they hold.

use std::ops::Range;

use flux_core::Rope;
use flux_syntax::Syntax;
use flux_syntax::tree_sitter::Node;

/// This many lines above are looked through: of a longer function, its end.
const REACH: usize = 400;

/// A name longer than this is no variable's.
const NAME_MAX: usize = 120;

/// The variables named at the lines of the function `line` is in, from its head to `line`; at the
/// top of a file, its text up to there. By lines, in their order, each once at a line. Without a
/// parsed tree nothing is known.
pub fn named_variables(syntax: &Syntax, text: &Rope, line: usize) -> Vec<(usize, Vec<String>)> {
    let Some(at) = first_word(text, line) else {
        return Vec::new();
    };
    let (_, Some(tree)) = syntax.tree_at(at) else {
        return Vec::new();
    };
    let root = tree.root_node();
    let stands = root.descendant_for_byte_range(at, at).unwrap_or(root);
    let whole = std::iter::successors(Some(stands), Node::parent)
        .find(is_function)
        .unwrap_or(root);
    let lines = line.saturating_sub(REACH)..line + 1;
    let mut found: Vec<(usize, Vec<String>)> = Vec::new();
    let mut cursor = whole.walk();
    loop {
        let node = cursor.node();
        if (node == whole || is_searched(&node, &lines, at)) && cursor.goto_first_child() {
            continue;
        }
        let line = node.start_position().row;
        if lines.contains(&line)
            && let Some(name) = variable(&node, text)
        {
            match found.last_mut().filter(|(last, _)| *last == line) {
                Some((_, names)) if names.contains(&name) => {}
                Some((_, names)) => names.push(name),
                None => found.push((line, vec![name])),
            }
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() || cursor.node() == whole {
                return found;
            }
        }
    }
}

/// Whether the nodes in `node` count: not out of the lines, nor in another function, whose variables
/// are its own; the program stands `at` this byte.
fn is_searched(node: &Node, lines: &Range<usize>, at: usize) -> bool {
    let near = node.start_position().row < lines.end && node.end_position().row >= lines.start;
    let another = is_function(node) && !(node.start_byte()..node.end_byte()).contains(&at);
    near && !another && node.kind() != "variable_name"
}

/// The variable `node` names, if it is the name of one.
fn variable(node: &Node, text: &Rope) -> Option<String> {
    let range = node.start_byte()..node.end_byte();
    if !names_variable(node) || range.len() > NAME_MAX || range.end > text.len_bytes() {
        return None;
    }
    let name = text.byte_slice(range.clone()).to_string();
    let itself = matches!(name.as_str(), "self" | "this" | "cls" | "super");
    (!itself && !is_part(node, text)).then_some(name)
}

/// `total` of `order.total`, `order->total` and `Order::total` is no variable, nor is `Order` there;
/// of `0..total` it is, and of the slice `orders[total::2]`.
fn is_part(node: &Node, text: &Rope) -> bool {
    let is_path = |beside: Option<Node>| beside.is_some_and(|it| it.kind() == "::");
    let mut before = text.chars_at(text.byte_to_char(node.start_byte()));
    let mut previous = || before.prev();
    let of_another = match previous() {
        Some('.') => previous() != Some('.'),
        Some('>') => previous() == Some('-'),
        Some(':') => previous() == Some(':') && is_path(node.prev_sibling()),
        _ => false,
    };
    let mut after = text.chars_at(text.byte_to_char(node.end_byte()));
    let has_more = after.next() == Some(':') && after.next() == Some(':');
    of_another || (has_more && is_path(node.next_sibling()))
}

/// The byte of the line's first word; none in an empty one.
fn first_word(text: &Rope, line: usize) -> Option<usize> {
    let start = text.try_line_to_char(line).ok()?;
    let at = text
        .get_line(line)?
        .chars()
        .position(|c| !c.is_whitespace())?;
    Some(text.char_to_byte(start + at))
}

/// A function, a method, a closure, in the words of the grammars there are; not a call of one, nor a
/// type.
fn is_function(node: &Node) -> bool {
    let kind = node.kind();
    let named = [
        "function",
        "method",
        "closure",
        "lambda",
        "func_literal",
        "constructor",
    ];
    let other = [
        "call",
        "invocation",
        "type",
        "signature",
        "modifiers",
        "declarator",
        "name",
        "parameter",
        "body",
    ];
    node.is_named()
        && node.child_count() > 0
        && named.iter().any(|word| kind.contains(word))
        && !other.iter().any(|word| kind.contains(word))
}

/// The name of a variable; not that of a function where it is written, nor of an argument in a call.
fn names_variable(node: &Node) -> bool {
    let known = matches!(
        node.kind(),
        "identifier"
            | "variable_name"
            | "simple_identifier"
            | "shorthand_property_identifier"
            | "shorthand_property_identifier_pattern"
            | "shorthand_field_identifier"
    );
    let is_its = |parent: &Node, field| parent.child_by_field_name(field) == Some(*node);
    known
        && node.parent().is_none_or(|parent| match parent.kind() {
            "keyword_argument" => !is_its(&parent, "name"),
            "function_declarator" => !is_its(&parent, "declarator"),
            _ => !(is_function(&parent) && is_its(&parent, "name")),
        })
}

#[cfg(test)]
mod tests {
    use flux_syntax::language_by_name;

    use super::*;

    /// As `line: name name`; `§` in the code stands where the program does and goes away.
    fn named(language: &str, code: &str) -> Vec<String> {
        flux_syntax::standard::register();
        let line = code[..code.find('§').unwrap()].matches('\n').count();
        let text = Rope::from_str(&code.replacen('§', "", 1));
        let mut syntax = Syntax::new(language_by_name(language).unwrap());
        let job = syntax.parse_job(&text).unwrap();
        syntax.finish(job.run());
        named_variables(&syntax, &text, line)
            .into_iter()
            .map(|(line, names)| format!("{}: {}", line + 1, names.join(" ")))
            .collect()
    }

    #[test]
    fn a_function_names_its_variables_up_to_the_line() {
        let code = "const orders = [];\nfunction total(order) {\n  let sum = 0;\n  \
                    for (const line of order.lines) {\n    §sum += line.price;\n  }\n  return sum;\n}\n";
        assert_eq!(
            named("javascript", code),
            ["2: order", "3: sum", "4: line order", "5: sum line"]
        );
    }

    #[test]
    fn parts_strings_comments_and_other_functions_are_left_out() {
        let code = "fn main() {\n    let total = 3; // total sum\n    let each = |n: u32| n + 1;\n    \
                    let text = \"total\";\n    §shop.total(total, Shop::text(0..each));\n}\n";
        assert_eq!(
            named("rust", code),
            ["2: total", "3: each", "4: text", "5: shop total each"]
        );
    }

    #[test]
    fn a_closure_has_its_own() {
        let code = "def outer(people):\n    limit = 40\n    def older(person):\n        \
                    §return person.age > pick(limit=limit)\n    return older\n";
        assert_eq!(named("python", code), ["3: person", "4: person pick limit"]);
    }

    #[test]
    fn a_path_is_no_variable_and_the_ends_of_a_slice_are() {
        let code = "def every(items, start, step):\n    §return items[start::step]\n";
        assert_eq!(
            named("python", code),
            ["1: items start step", "2: items start step"]
        );
        let code = "fn main() {\n    §println!(\"{}\", Order::total(Shop::<u8>::of(count)));\n}\n";
        assert_eq!(named("rust", code), ["2: println count"]);
    }

    #[test]
    fn a_lambda_of_several_lines_has_its_arguments() {
        let code = "older = filter(\n    lambda person: person.age\n    > §limit, people)\n";
        assert_eq!(named("python", code), ["2: person", "3: limit"]);
    }

    #[test]
    fn at_the_top_of_a_file_all_of_it_is_looked_through() {
        let code = "total = 1\n\ndef f(x):\n    return x\n\n§total = f(total)\n";
        assert_eq!(named("python", code), ["1: total", "6: total f"]);
    }

    #[test]
    fn a_function_of_go_has_its_arguments() {
        let code = "package main\n\nfunc work(j job, out chan string) {\n\t\
                    text := j.name\n\t§out <- text\n}\n";
        assert_eq!(named("go", code), ["3: j out", "4: text j", "5: out text"]);
    }

    #[test]
    fn nothing_is_known_of_an_empty_line_or_past_the_end() {
        flux_syntax::standard::register();
        let text = Rope::from_str("a = 1\n\n");
        let syntax = Syntax::new(language_by_name("python").unwrap());
        assert!(named_variables(&syntax, &text, 1).is_empty());
        assert!(named_variables(&syntax, &text, 90).is_empty());
        assert!(named_variables(&syntax, &text, 0).is_empty());
    }
}
