use std::ops::Range;

use crate::api::Snippet;
use crate::model::snippet::Parser;

pub fn parse(snippet: &str) -> Snippet {
    let mut parser = Parser {
        chars: snippet.chars().collect(),
        pos: 0,
        text: String::new(),
        len: 0,
        stops: Vec::new(),
    };
    parser.sequence(false);

    // The first occurrence of each number is its tab stop; mirrors (later occurrences) are not
    // tracked.
    let mut stops: Vec<(u32, Range<usize>)> = Vec::new();
    for (number, range) in parser.stops {
        if !stops.iter().any(|(n, _)| *n == number) {
            stops.push((number, range));
        }
    }
    let end = parser.len;
    if !stops.is_empty() && !stops.iter().any(|(n, _)| *n == 0) {
        stops.push((0, end..end));
    }
    // `$0` is the last stop.
    stops.sort_by_key(|(number, _)| if *number == 0 { u32::MAX } else { *number });
    Snippet {
        text: parser.text,
        tabstops: stops.into_iter().map(|(_, range)| range).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snippet(text: &str, tabstops: &[(usize, usize)]) -> Snippet {
        Snippet {
            text: text.to_string(),
            tabstops: tabstops.iter().map(|&(a, b)| a..b).collect(),
        }
    }

    #[test]
    fn plain_text_has_no_tabstops() {
        assert_eq!(parse("println!"), snippet("println!", &[]));
    }

    #[test]
    fn tabstops_in_order_with_final_last() {
        assert_eq!(
            parse("for ${1:x} in $2 {\n\t$0\n}"),
            snippet("for x in  {\n\t\n}", &[(4, 5), (9, 9), (13, 13)])
        );
        // Without `$0`: one at the end.
        assert_eq!(parse("foo($1)"), snippet("foo()", &[(4, 4), (5, 5)]));
        assert_eq!(
            parse("${2:b}${1:a}"),
            snippet("ba", &[(1, 2), (0, 1), (2, 2)])
        );
    }

    #[test]
    fn nested_placeholders() {
        assert_eq!(
            parse("${1:foo ${2:bar}}$0"),
            snippet("foo bar", &[(0, 7), (4, 7), (7, 7)])
        );
    }

    #[test]
    fn choices_take_the_first_option() {
        assert_eq!(parse("${1|one,two|}"), snippet("one", &[(0, 3), (3, 3)]));
        assert_eq!(parse(r"${1|a\,b,c|}"), snippet("a,b", &[(0, 3), (3, 3)]));
    }

    #[test]
    fn variables_become_their_default_or_nothing() {
        assert_eq!(parse("[$TM_SELECTED_TEXT]"), snippet("[]", &[]));
        assert_eq!(parse("${TM_FILENAME}.rs"), snippet(".rs", &[]));
        assert_eq!(parse("${NAME:default}"), snippet("default", &[]));
        assert_eq!(parse("${NAME:a $1 b}"), snippet("a  b", &[(2, 2), (4, 4)]));
    }

    #[test]
    fn transforms_are_dropped() {
        assert_eq!(
            parse("${1/(.*)/${1:/upcase}/g}x"),
            snippet("x", &[(0, 0), (1, 1)])
        );
    }

    #[test]
    fn escapes() {
        assert_eq!(parse(r"\$1 \} \\ \n"), snippet(r"$1 } \ \n", &[]));
        assert_eq!(parse(r"${1:a\}b}"), snippet("a}b", &[(0, 3), (3, 3)]));
    }

    #[test]
    fn malformed_constructs_are_literal() {
        assert_eq!(parse("cost: $"), snippet("cost: $", &[]));
        assert_eq!(parse("${1:open"), snippet("${1:open", &[]));
        assert_eq!(parse("${ x }"), snippet("${ x }", &[]));
        assert_eq!(parse("a $ b"), snippet("a $ b", &[]));
        assert_eq!(parse("${1|a,b}"), snippet("${1|a,b}", &[]));
    }

    #[test]
    fn mirrors_use_the_first_occurrence() {
        assert_eq!(parse("${1:x} = $1;"), snippet("x = ;", &[(0, 1), (5, 5)]));
    }

    #[test]
    fn multibyte_text_counts_characters() {
        assert_eq!(parse("Я😀${1:é}"), snippet("Я😀é", &[(2, 3), (3, 3)]));
    }
}
