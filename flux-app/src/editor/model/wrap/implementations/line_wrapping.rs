//! Wrapping a line: its items, where it may break, the indent of its continuations.

use flux_core::RopeSlice;
use flux_core::text::line_ending_len;

use crate::base::theme;
use crate::editor::model::wrap::{Item, LineWraps, Widths, WrapParams};

/// A row never gets narrower than this many spaces, however narrow the editor: a tiny width would
/// otherwise make a row of every character.
const MIN_COLUMNS: f32 = 10.;

fn is_blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// A row may start after these: the end of a clause, a path, an expression.
fn breaks_after(c: char) -> bool {
    matches!(
        c,
        ',' | ';'
            | '.'
            | ':'
            | ')'
            | ']'
            | '}'
            | '('
            | '['
            | '{'
            | '>'
            | '/'
            | '\\'
            | '|'
            | '&'
            | '='
            | '+'
            | '-'
            | '*'
            | '!'
            | '?'
    )
}

/// The width of a tab starting at display column `display`.
fn tab_columns(display: u32) -> u32 {
    let tab = theme::TAB_WIDTH as u32;
    tab - display % tab
}

/// Measures the characters of a line: their widths (`width_of` for all but tabs) and display
/// columns.
pub(in crate::editor::model::wrap) fn measure_line(
    chars: impl IntoIterator<Item = char>,
    width_of: &mut impl FnMut(char) -> f32,
    space: f32,
    items: &mut Vec<Item>,
) {
    items.clear();
    let mut display = 0;
    for c in chars {
        let (width, columns) = if c == '\t' {
            let columns = tab_columns(display);
            (columns as f32 * space, columns)
        } else {
            (width_of(c), 1)
        };
        items.push(Item { c, width, display });
        display += columns;
    }
}

/// Wraps a measured line: see the module's notes for where rows start.
pub(in crate::editor::model::wrap) fn wrap_items(items: &[Item], params: &WrapParams) -> LineWraps {
    let width = params.width.max(params.space * MIN_COLUMNS);
    let mut wraps = LineWraps::default();
    let total: f32 = items.iter().map(|item| item.width).sum();
    if total <= width {
        return wraps;
    }
    let indent = continuation_indent(items, params, width);
    let wide = params.space * 1.5;
    let mut row_start = 0;
    let mut row_x = 0.;
    let mut x = 0.;
    // The latest columns where the current row may wrap: a word's start, else after punctuation
    // or next to a wide character.
    let mut word: Option<usize> = None;
    let mut other: Option<usize> = None;
    let mut i = 0;
    while i < items.len() {
        let item = items[i];
        let blank = is_blank(item.c);
        if i > row_start && !blank {
            let prev = items[i - 1];
            // Wide characters (CJK) are words of their own: a row may start at any of them.
            if is_blank(prev.c) || prev.width > wide || item.width > wide {
                word = Some(i);
            } else if breaks_after(prev.c) {
                other = Some(i);
            }
            // Spaces never overflow: they hang past the edge until the next word.
            if row_x + x + item.width > width {
                let at = word
                    .filter(|&at| at > row_start)
                    .or(other.filter(|&at| at > row_start))
                    .unwrap_or(i);
                wraps.breaks.push(at as u32);
                wraps.display_columns.push(items[at].display);
                row_start = at;
                row_x = indent;
                x = 0.;
                word = None;
                other = None;
                // The characters from `at` are laid out again on the new row.
                i = at;
                continue;
            }
        }
        x += item.width;
        i += 1;
    }
    if !wraps.breaks.is_empty() {
        wraps.indent = indent;
    }
    wraps
}

/// Where the wrapped parts of a line start: its indent (plus the additional one), unless that
/// leaves less than half the width for the text.
fn continuation_indent(items: &[Item], params: &WrapParams, width: f32) -> f32 {
    if !params.keep_indent {
        return 0.;
    }
    let Some(first_text) = items.iter().position(|item| !is_blank(item.c)) else {
        return 0.;
    };
    let indent = items[..first_text]
        .iter()
        .map(|item| item.width)
        .sum::<f32>()
        + params.extra_indent as f32 * params.space;
    if indent <= width / 2. { indent } else { 0. }
}

/// The characters of a line, without its line break.
pub(in crate::editor::model::wrap) fn line_chars(
    line: RopeSlice<'_>,
) -> impl Iterator<Item = char> + '_ {
    let len = line.len_chars() - line_ending_len(line);
    line.chars().take(len)
}

/// The advance of `c` at display column `display`, and the display columns it takes.
pub(in crate::editor::model::wrap) fn char_advance(
    c: char,
    display: u32,
    space: f32,
    widths: &mut Widths,
) -> (f32, u32) {
    if c == '\t' {
        let columns = tab_columns(display);
        (columns as f32 * space, columns)
    } else {
        (widths.width(c), 1)
    }
}

#[cfg(test)]
pub(in crate::editor::model::wrap) mod tests {
    use super::*;
    use crate::editor::model::wrap::{LINES_PER_FRAME, WrapMap};
    use flux_core::movement::Direction;
    use flux_core::{Range, Rope, TextChange};

    /// A monospace font of 1-wide characters; CJK (and ✨) 2 wide.
    pub(in crate::editor::model::wrap) fn width_of(c: char) -> f32 {
        if c >= '\u{1100}' { 2. } else { 1. }
    }

    fn params(width: f32) -> WrapParams {
        WrapParams {
            width,
            space: 1.,
            keep_indent: false,
            extra_indent: 0,
        }
    }

    fn wrap(line: &str, params: &WrapParams) -> LineWraps {
        let mut items = Vec::new();
        measure_line(line.chars(), &mut width_of, params.space, &mut items);
        wrap_items(&items, params)
    }

    /// The rows of `line` as strings.
    fn rows(line: &str, params: &WrapParams) -> Vec<String> {
        let wraps = wrap(line, params);
        let chars: Vec<char> = line.chars().collect();
        let mut starts = vec![0];
        starts.extend(wraps.breaks.iter().map(|&at| at as usize));
        starts.push(chars.len());
        starts
            .windows(2)
            .map(|pair| chars[pair[0]..pair[1]].iter().collect())
            .collect()
    }

    #[test]
    fn a_line_that_fits_is_one_row() {
        assert_eq!(rows("short line", &params(20.)), ["short line"]);
        assert_eq!(rows("", &params(20.)), [""]);
        assert_eq!(wrap("exactly ten", &params(11.)).breaks, Vec::<u32>::new());
    }

    #[test]
    fn words_wrap_after_the_spaces() {
        assert_eq!(
            rows("the quick brown fox jumps over", &params(12.)),
            ["the quick ", "brown fox ", "jumps over"]
        );
        // Spaces hang at the end of a row, however many.
        assert_eq!(
            rows("aaaa bbbb    cccc", &params(10.)),
            ["aaaa bbbb    ", "cccc"]
        );
    }

    #[test]
    fn a_long_word_wraps_after_punctuation_or_inside() {
        assert_eq!(
            rows("see https://example.com/a/b/c", &params(14.)),
            ["see ", "https://", "example.com/a/", "b/c"]
        );
        assert_eq!(
            rows("abcdefghijklmnopqrstuvwxyz", &params(10.)),
            ["abcdefghij", "klmnopqrst", "uvwxyz"]
        );
        // A word start is preferred to punctuation before it.
        assert_eq!(
            rows("x = foo.bar(baz)", &params(12.)),
            ["x = ", "foo.bar(baz)"]
        );
    }

    #[test]
    fn wide_characters_take_two_columns_and_wrap_between_them() {
        assert_eq!(
            rows("你好世界你好世界", &params(10.)),
            ["你好世界你", "好世界"]
        );
        assert_eq!(
            rows("ab 你好世界你好", &params(10.)),
            ["ab 你好世", "界你好"]
        );
    }

    #[test]
    fn tabs_expand_to_tab_stops() {
        // "a\tb": the tab takes 3 columns; "\t" at column 4 takes 4.
        let mut items = Vec::new();
        measure_line("a\tb\tc".chars(), &mut width_of, 1., &mut items);
        let widths: Vec<f32> = items.iter().map(|item| item.width).collect();
        assert_eq!(widths, [1., 3., 1., 3., 1.]);
        let displays: Vec<u32> = items.iter().map(|item| item.display).collect();
        assert_eq!(displays, [0, 1, 4, 5, 8]);
        // The display column at a break expands the next row's tabs.
        let wraps = wrap("aaaa bbbb\tcc dd", &params(10.));
        assert_eq!(wraps.breaks, [10]);
        assert_eq!(wraps.display_columns, [12]);
    }

    #[test]
    fn wrapped_parts_keep_the_indent() {
        let indented = WrapParams {
            keep_indent: true,
            ..params(16.)
        };
        let wraps = wrap("    one two three four", &indented);
        assert_eq!(wraps.indent, 4.);
        assert_eq!(
            rows("    one two three four", &indented),
            ["    one two ", "three four"]
        );
        // The extra indent adds to it.
        let extra = WrapParams {
            extra_indent: 2,
            ..indented
        };
        assert_eq!(wrap("    one two three four", &extra).indent, 6.);
        // An indent over half the width isn't kept.
        let deep = wrap("            one two three four", &indented);
        assert_eq!(deep.indent, 0.);
        // Without the option, wrapped parts start at the edge.
        assert_eq!(wrap("    one two three four", &params(16.)).indent, 0.);
    }

    #[test]
    fn rows_are_never_narrower_than_the_minimum() {
        // A width of 3 still gives rows of ten columns.
        assert_eq!(
            rows("abcdefghijklmnopqrstuvwxyz", &params(3.)),
            ["abcdefghij", "klmnopqrst", "uvwxyz"]
        );
    }

    /// A map laid out without a window, with [`width_of`].
    fn map_of(text: &Rope, params: WrapParams) -> WrapMap {
        let mut map = WrapMap {
            enabled: true,
            widths: Some(Widths::Fixed),
            ..WrapMap::default()
        };
        map.line_count = text.len_lines();
        map.params = Some(params);
        map.wrap_all(text);
        map
    }

    #[test]
    fn rows_and_lines_map_both_ways() {
        let text = Rope::from_str("one two three four five\nshort\n\nsix seven eight nine ten");
        let map = map_of(&text, params(10.));
        // "one two ", "three four ", "five" | "short" | "" | "six seven ", "eight nine ", "ten"
        assert_eq!(map.row_count(), 8);
        assert_eq!(
            (0..4).map(|line| map.line_to_row(line)).collect::<Vec<_>>(),
            [0, 3, 4, 5]
        );
        assert_eq!(
            (0..9).map(|row| map.row_to_line(row)).collect::<Vec<_>>(),
            [0, 0, 0, 1, 2, 3, 3, 3, 3]
        );
        assert_eq!(map.line_rows(0), 3);
        assert_eq!(map.line_rows(1), 1);
        // The caret at a wrap is on the next row.
        assert_eq!(map.row_in_line(0, 7), 0);
        assert_eq!(map.row_in_line(0, 8), 1);
        assert_eq!(map.row_of(&text, 8), 1);
        assert_eq!(map.row_of(&text, text.len_chars()), 7);
        let span = map.row_span(&text, 0, 1);
        assert_eq!((span.start, span.end, span.wraps), (8, 19, true));
        let span = map.row_span(&text, 0, 2);
        assert_eq!((span.start, span.end, span.wraps), (19, 23, false));
    }

    /// Replaces `from..to` of `text` with `insert`; the change for [`WrapMap::edited`].
    fn edit(text: &mut Rope, edits: &[(usize, usize, &str)]) -> TextChange {
        let old_text = text.clone();
        let changes = flux_core::ChangeSet::from_changes(
            text.len_chars(),
            edits
                .iter()
                .map(|&(from, to, insert)| (from, to, Some(insert.to_string()))),
        );
        changes.apply(text);
        TextChange { old_text, changes }
    }

    /// `edited` gives the rows a fresh layout of the new text gives.
    fn check_edit(before: &str, edits: &[(usize, usize, &str)]) {
        let mut text = Rope::from_str(before);
        let mut map = map_of(&text, params(10.));
        let change = edit(&mut text, edits);
        map.edited(&text, &[change]);
        let fresh = map_of(&text, params(10.));
        assert_eq!(map.lines, fresh.lines, "{:?}", text.to_string());
        assert_eq!(map.starts, fresh.starts);
    }

    #[test]
    fn edits_wrap_again_the_lines_they_touch() {
        let text = "aaaa bbbb cccc\nshort\ndddd eeee ffff";
        // Typing makes a line wrap; deleting joins it back.
        check_edit(text, &[(20, 20, " now longer than ten")]);
        check_edit(text, &[(4, 10, "")]);
        // A new line in the middle, lines joined, everything replaced.
        check_edit(text, &[(7, 7, "\nnew line here and more")]);
        check_edit(text, &[(14, 21, " ")]);
        check_edit(text, &[(0, text.chars().count(), "x")]);
        // Several cursors far apart.
        check_edit(text, &[(0, 0, "one more "), (21, 21, "two more words ")]);
        // An insertion at the very end.
        check_edit(text, &[(35, 35, "\nlast line that wraps around")]);
    }

    #[test]
    fn several_changes_in_a_row_are_applied_in_turn() {
        let mut text = Rope::from_str("one\ntwo\nthree");
        let mut map = map_of(&text, params(10.));
        let first = edit(&mut text, &[(3, 3, " and a long tail")]);
        let second = edit(&mut text, &[(0, 0, "head\n")]);
        map.edited(&text, &[first, second]);
        let fresh = map_of(&text, params(10.));
        assert_eq!(map.lines, fresh.lines);
        assert_eq!(map.row_count(), fresh.row_count());
    }

    #[test]
    fn x_and_columns_on_wrapped_rows() {
        let text = Rope::from_str("    one two three four\nab\tc");
        let indented = WrapParams {
            keep_indent: true,
            ..params(16.)
        };
        let mut map = map_of(&text, indented);
        // "    one two " | "three four" at the indent (4).
        assert_eq!(map.x_of_column(&text, 0, 5), 5.);
        assert_eq!(map.x_of_column(&text, 0, 12), 4.);
        assert_eq!(map.x_of_column(&text, 0, 14), 6.);
        assert_eq!(map.column_for_x(&text, 0, 1, 0.), 12);
        assert_eq!(map.column_for_x(&text, 0, 1, 6.2), 14);
        assert_eq!(map.column_for_x(&text, 0, 1, 99.), 22);
        // Past the end of a wrapped row: before its last character (the space).
        assert_eq!(map.column_for_x(&text, 0, 0, 99.), 11);
        // A tab in a line that doesn't wrap.
        assert_eq!(map.x_of_column(&text, 1, 3), 4.);
        assert_eq!(map.column_for_x(&text, 1, 0, 3.9), 3);
    }

    /// Timing on a big file (`cargo test -p flux-app editor::wrap::tests::timing -- --ignored --nocapture`):
    /// wrapping 100 000 lines of prose at a new width, and an edit in the middle.
    #[test]
    #[ignore]
    fn timing_of_a_big_file() {
        let words = [
            "lorem",
            "ipsum",
            "dolor",
            "sit",
            "amet",
            "consectetur",
            "adipiscing",
        ];
        let mut source = String::new();
        for line in 0..100_000 {
            let count = [3, 8, 15, 30, 60][line % 5];
            let words: Vec<&str> = (0..count)
                .map(|i| words[(line + i) % words.len()])
                .collect();
            source.push_str(&words.join(" "));
            source.push('\n');
        }
        let mut text = Rope::from_str(&source);
        for width in [100., 60.] {
            let started = std::time::Instant::now();
            let map = map_of(&text, params(width));
            println!(
                "wrap {} lines at {width} columns: {} rows in {:?}",
                text.len_lines(),
                map.row_count(),
                started.elapsed()
            );
        }
        let mut map = map_of(&text, params(100.));
        let middle = text.line_to_char(50_000) + 10;
        let change = edit(&mut text, &[(middle, middle, "typed ")]);
        let started = std::time::Instant::now();
        map.edited(&text, &[change]);
        println!("an edit: {:?}", started.elapsed());
    }

    #[test]
    fn a_long_document_wraps_over_frames_the_lines_on_screen_first() {
        let line = "one two three four five six seven";
        let source = vec![line; LINES_PER_FRAME * 2 + 10].join("\n");
        let text = Rope::from_str(&source);
        let mut map = WrapMap {
            enabled: true,
            widths: Some(Widths::Fixed),
            ..WrapMap::default()
        };
        // The first frame: the lines on screen (far down) and the first chunk.
        let screen = LINES_PER_FRAME + 500..LINES_PER_FRAME + 530;
        assert!(map.layout_rows(&text, params(10.), screen.clone()));
        assert!(map.pending());
        assert_eq!(map.line_rows(0), 4);
        assert_eq!(map.line_rows(screen.start), 4);
        assert_eq!(map.line_rows(LINES_PER_FRAME + 1), 1);
        // The next frames: the rest, then nothing to do.
        assert!(map.layout_rows(&text, params(10.), 0..0));
        assert!(map.layout_rows(&text, params(10.), 0..0));
        assert!(!map.pending());
        assert!(!map.layout_rows(&text, params(10.), 0..0));
        assert_eq!(map.row_count(), text.len_lines() * 4);
        let fresh = map_of(&text, params(10.));
        assert_eq!(map.lines, fresh.lines);
    }

    #[test]
    fn up_and_down_go_by_rows_and_keep_the_x() {
        let text = Rope::from_str("one two three four five\nshort\nsix seven eight");
        let mut map = map_of(&text, params(10.));
        // "one two " | "three four " | "five" | "short" | "six seven " | "eight"
        let at = |pos| Range::point(pos);
        let down = |map: &mut WrapMap, range| {
            map.move_vertically(&text, range, Direction::Forward, 1, false)
        };
        let up = |map: &mut WrapMap, range| {
            map.move_vertically(&text, range, Direction::Backward, 1, false)
        };
        // From "two" (x 5) down: "three four " → column 13 ("thr|ee"); down: "five", its end.
        let r = down(&mut map, at(5));
        assert_eq!(r.head, 13);
        let r = down(&mut map, r);
        assert_eq!(r.head, 23);
        // A short line: its end; then the goal brings the x back.
        let r = down(&mut map, r);
        assert_eq!(r.head, 24 + 5);
        let r = down(&mut map, r);
        assert_eq!(r.head, 30 + 5);
        let r = up(&mut map, r);
        assert_eq!(r.head, 24 + 5);
        // Up from the first row: the document's start; down from the last: its end.
        assert_eq!(up(&mut map, at(3)).head, 0);
        assert_eq!(down(&mut map, at(42)).head, text.len_chars());
        // Several rows at once (Page Down).
        let r = map.move_vertically(&text, at(1), Direction::Forward, 3, false);
        assert_eq!(r.head, 24 + 1);
    }
}
