use std::collections::HashMap;

use crate::debug::model::inline_values::{Held, LineValues};

/// More of them on a line would be read by nobody.
const PER_LINE: usize = 3;

/// A longer value is cut: whole, it is in the list of variables.
const VALUE_MAX: usize = 60;

/// Puts what `variables` hold at the lines that name them (`named`: by lines, in their order). Each
/// variable is at the last of its lines only: that is what it holds there now, and the lines above
/// may have seen another value. Of two variables with one name the first counts: the inner one.
pub(crate) fn inline_values(
    named: &[(usize, Vec<String>)],
    variables: &[Held<'_>],
) -> Vec<LineValues> {
    let mut held: HashMap<&str, &Held<'_>> = HashMap::new();
    for variable in variables.iter().filter(|variable| says_something(variable)) {
        held.entry(variable.name).or_insert(variable);
    }
    let mut lines = Vec::new();
    for (line, names) in named.iter().rev() {
        let mut here: Vec<&Held<'_>> = Vec::new();
        for name in names {
            if let Some(variable) = held.remove(name.as_str()) {
                here.push(variable);
            }
        }
        // What has just changed is what one looks for.
        here.sort_by_key(|variable| !variable.changed);
        here.truncate(PER_LINE);
        if !here.is_empty() {
            let texts: Vec<String> = here
                .iter()
                .map(|variable| format!("{} = {}", variable.name, short(variable.value)))
                .collect();
            lines.push(LineValues {
                line: *line,
                text: texts.join(", "),
                changed: here.iter().any(|variable| variable.changed),
            });
        }
    }
    lines.reverse();
    lines
}

/// A function in a variable says nothing by its value, nor does a variable without one.
fn says_something(variable: &Held<'_>) -> bool {
    let function = |text: &str| {
        let text = text.trim_start().to_lowercase();
        [
            "function",
            "ƒ",
            "<function",
            "async function",
            "class ",
            "<class",
            "module",
        ]
        .iter()
        .any(|word| text.starts_with(word))
    };
    !variable.value.trim().is_empty()
        && !function(variable.value)
        && !variable.kind.is_some_and(function)
}

/// On one line and not too long.
fn short(value: &str) -> String {
    let mut words = String::new();
    for word in value.split_whitespace() {
        if !words.is_empty() {
            words.push(' ');
        }
        words.push_str(word);
        if words.chars().count() > VALUE_MAX {
            let cut: String = words.chars().take(VALUE_MAX).collect();
            return format!("{}…", cut.trim_end());
        }
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(lines: &[(usize, &str)]) -> Vec<(usize, Vec<String>)> {
        let names = |names: &str| names.split(' ').map(str::to_string).collect();
        lines
            .iter()
            .map(|(line, text)| (*line, names(text)))
            .collect()
    }

    fn held<'a>(name: &'a str, value: &'a str, changed: bool) -> Held<'a> {
        Held {
            name,
            value,
            kind: None,
            changed,
        }
    }

    fn shown(lines: &[LineValues]) -> Vec<String> {
        let line = |line: &LineValues| {
            let mark = if line.changed { "*" } else { "" };
            format!("{}{mark} {}", line.line, line.text)
        };
        lines.iter().map(line).collect()
    }

    #[test]
    fn a_variable_is_at_the_last_line_that_names_it() {
        let named = named(&[(1, "order"), (2, "sum"), (3, "line order"), (4, "sum line")]);
        let variables = [
            held("order", "{id: 0}", false),
            held("sum", "3", true),
            held("line", "{sku: 'cup'}", false),
        ];
        assert_eq!(
            shown(&inline_values(&named, &variables)),
            ["3 order = {id: 0}", "4* sum = 3, line = {sku: 'cup'}"]
        );
    }

    #[test]
    fn a_line_has_three_at_most_and_the_changed_ones_first() {
        let named = named(&[(7, "a b c d")]);
        let variables = ["a", "b", "c", "d"].map(|name| held(name, "1", name == "d"));
        assert_eq!(
            shown(&inline_values(&named, &variables)),
            ["7* d = 1, a = 1, b = 1"]
        );
    }

    #[test]
    fn functions_and_empty_values_say_nothing() {
        let named = named(&[(1, "f g h x")]);
        let mut typed = held("h", "0x100003f20", false);
        typed.kind = Some("function");
        let variables = [
            held("f", "ƒ total(order)", false),
            held("g", "<function older at 0x10>", false),
            typed,
            held("x", " ", false),
        ];
        assert!(inline_values(&named, &variables).is_empty());
    }

    #[test]
    fn a_long_value_is_cut_and_stays_on_the_line() {
        let long = format!("\"Подарок:\n  {}\"", "д".repeat(100));
        let named = named(&[(0, "note")]);
        let shown = inline_values(&named, &[held("note", &long, false)]);
        let text = &shown[0].text;
        assert!(text.starts_with("note = \"Подарок: д") && text.ends_with('…'));
        assert_eq!(text.chars().count(), "note = ".len() + VALUE_MAX + 1);
    }

    #[test]
    fn of_two_variables_with_one_name_the_inner_one_counts() {
        let named = named(&[(3, "i")]);
        let variables = [held("i", "2", false), held("i", "9", false)];
        assert_eq!(shown(&inline_values(&named, &variables)), ["3 i = 2"]);
    }
}
