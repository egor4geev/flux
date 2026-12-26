//! Stripping Markdown and Flux-specific markup for plain-text targets (titles, notifications,
//! subagent previews) and standard-Markdown targets (Telegram / Flux Remote).

use std::ops::Range;

use crate::model::markdown::{
    CalloutKind, InlineIndex, block_texts, fence_start, heading_level, is_fence_end, list_marker,
    parse, parse_inline, task_marker,
};

use super::block_parsing::is_same_fence_family;
use super::inline_parsing::{MAX_INLINE_DEPTH, run_length_in};

/// Removes Flux-only chat extensions (`:green[…]`, `==…==`, `> [!note] …`) while keeping standard
/// Markdown (`**bold**`, `` `code` ``, fenced code blocks, lists, tables, links) intact — for
/// Telegram and other external Markdown consumers.
pub fn strip_flux_markup(markdown: &str) -> String {
    let lines: Vec<&str> = markdown.split('\n').collect();
    let mut out = Vec::with_capacity(lines.len());
    let mut open_fence: Option<(&str, usize)> = None;
    let mut in_quote = false;
    for line in lines {
        let trimmed = line.trim_start();
        if let Some((fence, inner)) = &mut open_fence {
            if is_fence_end(trimmed, fence) {
                if *inner == 0 {
                    open_fence = None;
                } else {
                    *inner -= 1;
                }
            } else if let Some((other, info)) = fence_start(trimmed)
                && is_same_fence_family(other, fence)
                && !info.is_empty()
            {
                *inner += 1;
            }
            out.push(line.to_string());
            continue;
        }
        if let Some((fence, _)) = fence_start(trimmed) {
            open_fence = Some((fence, 0));
            in_quote = false;
            out.push(line.to_string());
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('>') {
            let after_gt = rest.strip_prefix(' ').unwrap_or(rest);
            if !in_quote && let Some((kind, title)) = CalloutKind::parse_header(after_gt) {
                in_quote = true;
                let prefix_len = line.len() - trimmed.len();
                let indent = &line[..prefix_len];
                let label = if title.is_empty() {
                    kind.default_title().to_string()
                } else {
                    strip_flux_inline(title)
                };
                out.push(format!("{indent}> **{label}**"));
                continue;
            }
            in_quote = true;
            out.push(strip_flux_inline(line));
            continue;
        }
        in_quote = false;
        out.push(strip_flux_inline(line));
    }
    out.join("\n")
}

/// Strips `:color[…]` and `==…==` on a single non-code line, preserving inline code spans,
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

/// Stands in for `_` while a title is parsed: a character no title holds.
const KEPT_UNDERSCORE: &str = "\u{E000}";

/// A chat's title without markup: as [`plain_inline`], but the names and numbers in it are the
/// user's own words and stay (`Fix __init__.py`, `3. Report`).
pub fn plain_title(title: &str) -> String {
    let trimmed = title.trim();
    let numbered = list_marker(trimmed).filter(|(marker, _)| marker != "•");
    let (number, body) = match numbered {
        Some((_, rest)) if task_marker(rest).is_none() => {
            (&trimmed[..trimmed.len() - rest.len()], rest)
        }
        _ => ("", trimmed),
    };
    let plain = plain_inline(&body.replace('_', KEPT_UNDERSCORE));
    format!("{number}{}", plain.replace(KEPT_UNDERSCORE, "_"))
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
    fn a_title_keeps_the_names_and_numbers_of_its_author() {
        for kept in [
            "Fix __init__.py",
            "3. Report",
            "_private and a == b",
            "2) snake_case",
        ] {
            assert_eq!(plain_title(kept), kept);
        }
        assert_eq!(plain_title("3. :green[Report] ==now=="), "3. Report now");
        assert_eq!(plain_title("## **Release** `__main__`"), "Release __main__");
        assert_eq!(plain_title("- [x] :blue[Done]"), "Done");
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
