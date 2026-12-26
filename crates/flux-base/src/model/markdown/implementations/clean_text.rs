//! Stripping Markdown and Flux-specific markup for plain-text targets (titles, notifications,
//! subagent previews) and standard-Markdown targets (Telegram / Flux Remote).

use std::ops::Range;

use crate::model::markdown::{
    CalloutKind, InlineIndex, block_texts, fence_start, heading_level, is_fence_end, is_rule,
    list_marker, parse, parse_inline, task_marker,
};

use super::block_parsing::is_same_fence_family;
use super::inline_parsing::{MAX_INLINE_DEPTH, run_length_in};

/// Removes Flux-only chat extensions (`:green[…]`, `==…==`, `> [!note] …`) while keeping standard
/// Markdown (`**bold**`, `` `code` ``, fenced code blocks, lists, tables, links) intact — for
/// Telegram and other external Markdown consumers.
pub fn strip_flux_markup(markdown: &str) -> String {
    let lines: Vec<&str> = markdown.split('\n').collect();
    strip_lines(&lines, 0).join("\n")
}

/// Quotes nested deeper keep their lines as they are, as the parser of callouts does.
const MAX_QUOTE_DEPTH: usize = 16;

fn strip_lines(lines: &[&str], depth: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    while let Some(&line) = lines.get(out.len()) {
        let from = out.len();
        let trimmed = line.trim_start();
        let run = |more: fn(&str) -> bool| {
            let rest = lines[from + 1..].iter();
            from + 1 + rest.take_while(|line| more(line.trim_start())).count()
        };
        if let Some((fence, _)) = fence_start(trimmed) {
            let to = fence_end(lines, from, fence);
            out.extend(lines[from..to].iter().map(|line| line.to_string()));
        } else if trimmed.starts_with('>') {
            let to = run(|line| line.starts_with('>'));
            strip_quote(&lines[from..to], depth, &mut out);
        } else {
            // A span may go on over the lines of its paragraph.
            let to = match continues(trimmed) {
                true => run(|line| continues(line) && list_marker(line).is_none()),
                false => from + 1,
            };
            let text = strip_flux_inline(&lines[from..to].join("\n"));
            out.extend(text.split('\n').map(str::to_string));
        }
    }
    out
}

/// The line is of a paragraph or a list item, which the next line may go on.
fn continues(line: &str) -> bool {
    !line.is_empty()
        && !line.starts_with(['>', '|'])
        && heading_level(line).is_none()
        && fence_start(line).is_none()
        && !is_rule(line)
}

/// The index after the code block that `fence` opens at `from`.
fn fence_end(lines: &[&str], from: usize, fence: &str) -> usize {
    let mut inner = 0;
    for (index, line) in lines.iter().enumerate().skip(from + 1) {
        let line = line.trim_start();
        if is_fence_end(line, fence) {
            if inner == 0 {
                return index + 1;
            }
            inner -= 1;
        } else if let Some((other, info)) = fence_start(line)
            && is_same_fence_family(other, fence)
            && !info.is_empty()
        {
            inner += 1;
        }
    }
    lines.len()
}

fn strip_quote(lines: &[&str], depth: usize, out: &mut Vec<String>) {
    if depth >= MAX_QUOTE_DEPTH {
        out.extend(lines.iter().map(|line| strip_flux_inline(line)));
        return;
    }
    let (marks, bodies): (Vec<&str>, Vec<&str>) = lines
        .iter()
        .map(|line| {
            let rest = &line.trim_start()[1..];
            let body = rest.strip_prefix(' ').unwrap_or(rest);
            line.split_at(line.len() - body.len())
        })
        .unzip();
    let mut from = 0;
    if let Some((kind, title)) = CalloutKind::parse_header(bodies[0]) {
        let label = if title.is_empty() {
            kind.default_title().to_string()
        } else {
            strip_flux_inline(title)
        };
        out.push(format!("{} **{label}**", marks[0].trim_end()));
        from = 1;
    }
    let texts = strip_lines(&bodies[from..], depth + 1);
    out.extend(
        marks[from..]
            .iter()
            .zip(texts)
            .map(|(mark, text)| format!("{mark}{text}")),
    );
}

/// Strips `:color[…]` and `==…==` in a text without blocks of code, preserving inline code spans,
/// link targets, ordinary `==` comparisons, and standard Markdown verbatim.
fn strip_flux_inline(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let index = InlineIndex::new(&chars);
    let mut out = String::with_capacity(line.len());
    strip_flux_chars(&chars, 0..chars.len(), &index, &mut out, 0);
    out
}

fn strip_flux_chars(
    chars: &[char],
    range: Range<usize>,
    index: &InlineIndex,
    out: &mut String,
    depth: usize,
) {
    if depth >= MAX_INLINE_DEPTH {
        out.extend(&chars[range]);
        return;
    }
    let limit = range.end;
    let mut i = range.start;
    while i < limit {
        let c = chars[i];
        match c {
            '\\' if i + 1 < limit && chars[i + 1].is_ascii_punctuation() => {
                out.push(c);
                out.push(chars[i + 1]);
                i += 2;
            }
            '`' => {
                let run = run_length_in(chars, i, limit, '`');
                match index.find_backticks(i + run, run, limit) {
                    Some(end) => {
                        out.extend(&chars[i..end + run]);
                        i = end + run;
                    }
                    None => {
                        out.extend(&chars[i..i + run]);
                        i += run;
                    }
                }
            }
            '=' => {
                let run = run_length_in(chars, i, limit, '=');
                if run == 2
                    && let Some(end) = index.marker_end(chars, i, limit)
                {
                    strip_flux_chars(chars, i + 2..end, index, out, depth + 1);
                    i = end + 2;
                } else {
                    out.extend(&chars[i..i + run]);
                    i += run;
                }
            }
            ':' => match index.color_span_at(chars, i, limit) {
                Some((_, inner, next)) => {
                    strip_flux_chars(chars, inner, index, out, depth + 1);
                    i = next;
                }
                None => {
                    out.push(':');
                    i += 1;
                }
            },
            '[' => match index.link_at(chars, i, limit) {
                Some((label, next)) => {
                    out.push('[');
                    strip_flux_chars(chars, label.clone(), index, out, depth + 1);
                    out.extend(&chars[label.end..next]);
                    i = next;
                }
                None => {
                    out.push('[');
                    i += 1;
                }
            },
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
}

/// Plain text of a single line or title: strips leading block prefixes (`#`, `- [x]`, `> [!note]`)
/// and all inline formatting (`**`, `*`, `~~`, `==`, `:color[…]`, links, code ticks).
pub fn plain_inline(text: &str) -> String {
    let trimmed = text.trim();
    let body = if let Some((_, heading)) = heading_level(trimmed) {
        heading
    } else if let Some(rest) = trimmed.strip_prefix('>') {
        let rest = rest.strip_prefix(' ').unwrap_or(rest);
        match CalloutKind::parse_header(rest) {
            Some((_, title)) if !title.is_empty() => title,
            Some((kind, _)) => return kind.default_title().to_string(),
            None => rest,
        }
    } else if let Some((_, rest)) = list_marker(trimmed) {
        task_marker(rest).map_or(rest, |(_, body)| body)
    } else {
        text
    };
    parse_inline(body)
        .into_iter()
        .map(|span| span.text)
        .collect()
}

/// A chat's title without Flux's colors and highlight. The rest is the user's own words and stays
/// as it is: `src/*.rs`, `__init__.py`, `3. Report`.
pub fn plain_title(title: &str) -> String {
    strip_flux_inline(title.trim())
}

/// First non-empty plain-text line of a Markdown message (for OS notifications and short previews).
pub fn plain_first_line(markdown: &str) -> Option<String> {
    block_texts(&parse(markdown))
        .into_iter()
        .flat_map(|text| {
            text.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_flux_markup_removes_colors_markers_and_callouts_but_keeps_code() {
        let input = concat!(
            "## План\n",
            "Статус: :green[готово], риск :red[высокий], ==важное место== и **жирный**.\n",
            "В коде `:green[ok]` и `==raw==` не трогаем, и a == b == c тоже.\n",
            "Вложенно: :orange[**очень ==важно==**] и :blue[см. [доки](https://x.y)].\n",
            "\n",
            "> [!warning] :orange[Внимание] тут\n",
            "> Текст с ==маркером==.\n",
            "\n",
            "```rust\n",
            "let s = \":green[keep] ==keep==\";\n",
            "// > [!note] keep\n",
            "```",
        );
        let cleaned = strip_flux_markup(input);
        assert!(cleaned.contains("Статус: готово, риск высокий, важное место и **жирный**."));
        assert!(
            cleaned.contains("В коде `:green[ok]` и `==raw==` не трогаем, и a == b == c тоже.")
        );
        assert!(cleaned.contains("Вложенно: **очень важно** и см. [доки](https://x.y)."));
        assert!(cleaned.contains("> **Внимание тут**"));
        assert!(cleaned.contains("> Текст с маркером."));
        assert!(cleaned.contains("let s = \":green[keep] ==keep==\";"));
        assert!(cleaned.contains("// > [!note] keep"));
    }

    #[test]
    fn plain_inline_cleans_titles_without_losing_words() {
        assert_eq!(
            plain_inline("Fix :green[login] and ==auth== with ~~old~~ **code**"),
            "Fix login and auth with old code"
        );
        assert_eq!(plain_inline("## :blue[Release] 0.11.0"), "Release 0.11.0");
        assert_eq!(plain_inline("- [x] :green[Done]"), "Done");
        assert_eq!(plain_inline("> [!note] :violet[Check]"), "Check");
        assert_eq!(
            plain_inline("Keep `:green[raw]` code"),
            "Keep :green[raw] code"
        );
        assert_eq!(
            plain_inline("snake_case and a == b"),
            "snake_case and a == b"
        );
    }

    #[test]
    fn a_title_keeps_the_words_of_its_author() {
        for kept in [
            "Fix __init__.py",
            "3. Report",
            "2) snake_case",
            "src/*.rs, tests/*.rs",
            "C:\\.config and a == b",
            "> 5 errors, # 7",
        ] {
            assert_eq!(plain_title(kept), kept);
        }
        assert_eq!(plain_title("3. :green[Report] ==now=="), "3. Report now");
    }

    #[test]
    fn markup_over_several_lines_is_removed() {
        assert_eq!(
            strip_flux_markup(":green[готово\nвсё] и ==важное\n  слово==\n\nконец"),
            "готово\nвсё и важное\n  слово\n\nконец"
        );
        assert_eq!(strip_flux_markup("- ==a\n  b==\n- c"), "- a\n  b\n- c");
        assert_eq!(strip_flux_markup("> :red[a\n> b]\nc"), "> a\n> b\nc");
        // Not over the end of a paragraph, an item or a heading.
        for kept in ["==a\n\nb==", "- ==a\n- b==", "# ==a\nb==", "`==a\nb==`"] {
            assert_eq!(strip_flux_markup(kept), kept);
        }
    }

    #[test]
    fn code_in_a_quote_stays() {
        let quote = "> ```\n> let s = \"==a==\";\n> ```";
        assert_eq!(strip_flux_markup(quote), quote);
        assert_eq!(
            strip_flux_markup("> [!tip] ==T==\n> > :red[x]\n> ```\n> ==y==\n> ```\n> ==z=="),
            "> **T**\n> > x\n> ```\n> ==y==\n> ```\n> z"
        );
        let deep = format!("{} ==x==", ">".repeat(5_000));
        assert!(strip_flux_markup(&deep).ends_with(" x"));
    }

    #[test]
    fn plain_first_line_extracts_clean_notification_summary() {
        assert_eq!(
            plain_first_line("# :green[Все тесты] ==зелёные==\nПодробности").as_deref(),
            Some("Все тесты зелёные")
        );
        assert_eq!(
            plain_first_line("> [!note]\n> :green[Готово], проверено.").as_deref(),
            Some("Готово, проверено.")
        );
        assert_eq!(
            plain_first_line("> [!warning] ==Осторожно==\n> Детали").as_deref(),
            Some("Осторожно")
        );
        assert_eq!(
            plain_first_line("- [x] :green[Собрано]").as_deref(),
            Some("Собрано")
        );
        assert_eq!(plain_first_line("   \n  "), None);
    }

    #[test]
    fn strip_flux_markup_and_plain_inline_preserve_code_and_comparisons() {
        let cases = [
            "a == b && c == d",
            "if x==0 and y==1",
            "status==200, ok==true",
            "a === b and ===foo== and ==foo===",
            "a !== b && c !== d",
            "a ==> b ==> c and a <== b <== c",
            "==unclosed and x==1",
            "Keep `a == b` and `==raw==` and `:green[raw]`",
            "[docs](https://example.com/==keep==/:green[keep])",
        ];
        for case in cases {
            assert_eq!(
                strip_flux_markup(case),
                case,
                "strip_flux_markup altered {case:?}"
            );
        }
        assert_eq!(
            strip_flux_markup("[см. :blue[доки]](https://example.com/==keep==)"),
            "[см. доки](https://example.com/==keep==)"
        );
        assert_eq!(
            plain_inline("if x==0 and y==1 and ==important=="),
            "if x==0 and y==1 and important"
        );
        assert_eq!(
            plain_inline("===foo== and ==foo==="),
            "===foo== and ==foo==="
        );
    }

    #[test]
    fn deep_nesting_and_long_unclosed_markers_do_not_overflow_or_hang_in_plain_text() {
        use std::time::Instant;
        let handle = std::thread::Builder::new()
            .stack_size(512 * 1024)
            .spawn(|| {
                let start = Instant::now();
                let nested = format!("{}ok{}", ":green[".repeat(5_000), "]".repeat(5_000));
                assert!(strip_flux_markup(&nested).contains("ok"));
                assert!(plain_inline(&nested).contains("ok"));
                assert!(plain_first_line(&nested).unwrap().contains("ok"));

                let unclosed = ":green[".repeat(10_000);
                assert_eq!(strip_flux_markup(&unclosed), unclosed);
                assert_eq!(plain_inline(&unclosed), unclosed);

                let tail_closed = format!("{unclosed}tail]");
                assert!(strip_flux_markup(&tail_closed).ends_with("tail"));
                assert!(plain_inline(&tail_closed).ends_with("tail"));

                let unclosed_marks = "==word ".repeat(10_000);
                assert_eq!(strip_flux_markup(&unclosed_marks), unclosed_marks);
                assert_eq!(plain_inline(&unclosed_marks), unclosed_marks);
                assert!(
                    start.elapsed().as_secs() < 2,
                    "plain text hardening took {:?}",
                    start.elapsed()
                );
            })
            .unwrap();
        handle.join().unwrap();
    }
}
