//! Where the lines of a text go when it is edited, for what is held to a line and not to a place in
//! it: breakpoints, the line where the program stands, the values after a line. A line pushed down by ⏎ takes
//! its breakpoint along, a deleted one takes it away, and a text rewritten from outside — a formatter, an agent,
//! git — is compared line by line, so that each breakpoint finds its code again.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ops::Range;

use flux_core::text::{line_ending_len, line_start};
use flux_core::transaction::Operation;
use flux_core::{Assoc, ChangeSet, Rope, RopeSlice};
use flux_git::{Hunk, diff_lines};

/// A rewritten line is looked for this far from where it was.
const REACH: usize = 200;

/// How much of a line, counted from both ends, is still there when it is the same line rewritten.
const LIKENESS: f32 = 0.5;

/// The fewest characters of a line that can be told from others.
const SHORTEST: usize = 4;

/// Where each of `lines` of `old` is in `new`, the text after `changes`; `None` — it is gone. All that
/// is held to lines of the text is asked for at once: a rewritten block is compared once.
pub fn follow(lines: &[usize], changes: &ChangeSet, old: &Rope, new: &Rope) -> Vec<Option<usize>> {
    let mut places: Vec<Option<usize>> = lines.iter().map(|line| Some(*line)).collect();
    if lines.is_empty() {
        return places;
    }
    let blocks = blocks(changes, old, new);
    // By block, which of `lines` stand in it.
    let mut inside: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (index, &line) in lines.iter().enumerate() {
        let next = blocks.partition_point(|block| block.old.end as usize <= line);
        if (blocks.get(next)).is_some_and(|block| block.old.start as usize <= line) {
            inside.entry(next).or_default().push(index);
        } else if let Some(before) = next.checked_sub(1).map(|before| &blocks[before]) {
            places[index] = Some(line - before.old.end as usize + before.new.end as usize);
        }
    }
    let touched: Vec<&Hunk> = inside.keys().map(|block| &blocks[*block]).collect();
    let mut begun = beginnings(&touched, changes, old, new).into_iter();
    for (block, inside) in touched.iter().zip(inside.values()) {
        let begun: Vec<Option<usize>> = begun.by_ref().take(block.old.len()).collect();
        let asked: Vec<usize> = inside.iter().map(|index| lines[*index]).collect();
        let found = places_in_block(&asked, block, begun, old, new);
        for (index, place) in inside.iter().zip(found) {
            places[*index] = place;
        }
    }
    places
}

/// Whether the text of a line isn't what it was, but for the spaces around it.
pub fn rewritten(old: &Rope, line: usize, new: &Rope, now: usize) -> bool {
    line >= old.len_lines() || now >= new.len_lines() || words(old, line) != words(new, now)
}

/// The blocks of lines the change touches, in order; none when every line stays where it is — as it
/// does while one types.
fn blocks(changes: &ChangeSet, old: &Rope, new: &Rope) -> Vec<Hunk> {
    let mut blocks: Vec<Hunk> = Vec::new();
    let mut moved = false;
    let (mut at, mut now) = (0, 0);
    let mut ops = changes.ops().iter().peekable();
    while let Some(op) = ops.next() {
        let (from, from_now) = (at, now);
        match op {
            Operation::Retain(count) => {
                at += count;
                now += count;
                continue;
            }
            Operation::Delete(count) => at += count,
            Operation::Insert(text) => {
                now += text.chars().count();
                // What it replaces comes right after it.
                if let Some(Operation::Delete(count)) = ops.peek() {
                    at += count;
                    ops.next();
                }
            }
        }
        let first = old.char_to_line(from);
        let first_now = new.char_to_line(from_now);
        let (last, last_now) = (old.char_to_line(at), new.char_to_line(now));
        moved |= last != first || last_now != first_now;
        // Both end where a line starts: that line is as it was.
        let whole = at == line_start(old, last) && now == line_start(new, last_now);
        let end = |line: usize| (if whole { line } else { line + 1 }) as u32;
        match blocks.last_mut() {
            Some(block) if first < block.old.end as usize => {
                block.old.end = end(last).max(block.old.end);
                block.new.end = end(last_now).max(block.new.end);
            }
            _ => blocks.push(Hunk {
                old: first as u32..end(last),
                new: first_now as u32..end(last_now),
            }),
        }
    }
    // A deletion between `\r` and `\n` joins two breaks into one, and no line is seen to move.
    match moved || old.len_lines() != new.len_lines() {
        true => blocks,
        false => Vec::new(),
    }
}

/// Where `lines` of a block are; `begun` — where the beginnings of all its lines are.
fn places_in_block(
    lines: &[usize],
    block: &Hunk,
    begun: Vec<Option<usize>>,
    old: &Rope,
    new: &Rope,
) -> Vec<Option<usize>> {
    let is = block_words(new, &block.new);
    if is.is_empty() {
        return vec![None; lines.len()];
    }
    let was = block_words(old, &block.old);
    let certain = certain_places(&was, &is, begun, block.new.start as usize);
    let mut taken = vec![false; is.len()];
    for place in certain.iter().flatten() {
        taken[*place] = true;
    }
    lines
        .iter()
        .map(|line| {
            let index = line - block.old.start as usize;
            let place = certain[index].or_else(|| likely_place(index, &was[index], &is, &taken));
            place.map(|place| block.new.start as usize + place)
        })
        .collect()
}

/// Where in the block its lines are for certain, from its start: their text is there, or their
/// beginning is.
fn certain_places(
    was: &[String],
    is: &[String],
    begun: Vec<Option<usize>>,
    start: usize,
) -> Vec<Option<usize>> {
    let begun: Vec<Option<usize>> = begun
        .into_iter()
        .map(|now| now?.checked_sub(start).filter(|now| *now < is.len()))
        .collect();
    let same = |index: usize| begun[index].is_some_and(|now| is[now] == was[index]);
    if (0..was.len()).all(same) {
        return begun;
    }
    let hunks = diff_lines(&joined(was), &joined(is));
    (0..was.len())
        .map(|index| match same(index) {
            true => begun[index],
            false => equal_line(index, &hunks).or(begun[index]),
        })
        .collect()
}

/// Where a line that is nowhere for certain is: the free line that looks like it, or the one in its
/// turn. A bracket in its turn isn't it: such a line is anywhere.
fn likely_place(index: usize, was: &str, is: &[String], taken: &[bool]) -> Option<usize> {
    let turn = index.min(is.len() - 1);
    let near = turn.saturating_sub(REACH)..(turn + REACH + 1).min(is.len());
    let mut best: Option<(f32, usize)> = None;
    for now in near.filter(|now| !taken[*now]) {
        let likeness = likeness(was, &is[now]);
        if likeness >= LIKENESS && best.is_none_or(|(known, _)| likeness > known) {
            best = Some((likeness, now));
        }
    }
    let in_turn = || !taken[turn] && (short(was) || !short(&is[turn]));
    best.map(|(_, now)| now)
        .or_else(|| in_turn().then_some(turn))
}

/// The lines the beginnings of the lines of `blocks` — their first characters that aren't spaces —
/// are on now, one after another; `None` — it was deleted. One pass over the change for all of them:
/// a block may be the whole text.
fn beginnings(blocks: &[&Hunk], changes: &ChangeSet, old: &Rope, new: &Rope) -> Vec<Option<usize>> {
    let mut starts = Vec::new();
    for block in blocks {
        let first = block.old.start as usize;
        let mut start = line_start(old, first);
        for line in old.lines_at(first).take(block.old.len()) {
            // Not past the line's end, whatever ends it: the beginnings go in order.
            let length = line.len_chars() - line_ending_len(line);
            let spaces = line.chars().take(length).take_while(|c| c.is_whitespace());
            starts.push(start + spaces.count());
            start += line.len_chars();
        }
    }
    let ends = starts
        .iter()
        .flat_map(|at| [(*at, Assoc::After), (at + 1, Assoc::Before)]);
    let mapped = changes.map_sorted(ends);
    starts
        .iter()
        .zip(mapped.as_chunks::<2>().0)
        .map(|(at, now)| {
            let kept = *at >= old.len_chars() || now[1] == now[0] + 1;
            kept.then(|| new.char_to_line(now[0].min(new.len_chars())))
        })
        .collect()
}

/// The line of the new text the unchanged line `index` is.
fn equal_line(index: usize, hunks: &[Hunk]) -> Option<usize> {
    let next = hunks.partition_point(|hunk| hunk.old.end as usize <= index);
    if hunks
        .get(next)
        .is_some_and(|hunk| hunk.old.start as usize <= index)
    {
        return None;
    }
    Some(match next.checked_sub(1).map(|before| &hunks[before]) {
        Some(before) => index - before.old.end as usize + before.new.end as usize,
        None => index,
    })
}

/// A line without the spaces around it.
fn words(text: &Rope, line: usize) -> String {
    trimmed(text.line(line))
}

fn block_words(text: &Rope, lines: &Range<u32>) -> Vec<String> {
    let lines = text.lines_at(lines.start as usize).take(lines.len());
    lines.map(trimmed).collect()
}

fn trimmed(line: RopeSlice) -> String {
    Cow::<str>::from(line).trim().to_string()
}

fn joined(lines: &[String]) -> String {
    let mut text = String::with_capacity(lines.iter().map(|line| line.len() + 1).sum());
    for line in lines {
        text.push_str(line);
        text.push('\n');
    }
    text
}

/// A line of a sign or two, a closing bracket most often: every other block has one.
fn short(line: &str) -> bool {
    line.chars().nth(SHORTEST - 1).is_none()
}

/// How much of the longer line is at the beginning and at the end of the other one, 0–1.
fn likeness(a: &str, b: &str) -> f32 {
    if short(a) || short(b) {
        return 0.;
    }
    let (first, second) = (a.chars().count(), b.chars().count());
    let ahead = a.chars().zip(b.chars()).take_while(|(a, b)| a == b).count();
    let behind = (a.chars().rev().zip(b.chars().rev()))
        .take(first.min(second) - ahead)
        .take_while(|(a, b)| a == b)
        .count();
    (ahead + behind) as f32 / first.max(second) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str =
        "fn total() {\n    let sum = add(1);\n    let tax = sum * 2;\n    sum + tax\n}\n";

    /// The lines `lines` of `text` after the character ranges are replaced.
    fn moved(text: &str, edits: &[(usize, usize, &str)], lines: &[usize]) -> Vec<Option<usize>> {
        let old = Rope::from_str(text);
        let edits = edits
            .iter()
            .map(|&(from, to, with)| (from, to, Some(with.to_string())));
        let changes = ChangeSet::from_changes(old.len_chars(), edits);
        let mut new = old.clone();
        changes.apply(&mut new);
        follow(lines, &changes, &old, &new)
    }

    fn at(needle: &str) -> usize {
        TEXT.find(needle).expect("the text has it")
    }

    #[test]
    fn typing_in_a_line_moves_nothing() {
        let edits = [(at("add"), at("add") + 3, "subtract")];
        assert_eq!(moved(TEXT, &edits, &[0, 1, 4]), [Some(0), Some(1), Some(4)]);
    }

    #[test]
    fn enter_takes_the_code_along_and_leaves_it_at_the_end() {
        let start = [(at("let sum"), at("let sum"), "\n    ")];
        assert_eq!(moved(TEXT, &start, &[0, 1, 2]), [Some(0), Some(2), Some(3)]);
        // Before the indent, too.
        let start = [(at("    let sum"), at("    let sum"), "\n")];
        assert_eq!(moved(TEXT, &start, &[0, 1, 2]), [Some(0), Some(2), Some(3)]);
        let end = [(at("add(1);") + 7, at("add(1);") + 7, "\n    ")];
        assert_eq!(moved(TEXT, &end, &[1, 2]), [Some(1), Some(3)]);
        let middle = [(at("add"), at("add"), "\n        ")];
        assert_eq!(moved(TEXT, &middle, &[1, 2]), [Some(1), Some(3)]);
    }

    #[test]
    fn a_deleted_line_is_gone_and_the_ones_below_move_up() {
        let line = [(at("    let sum"), at("    let tax"), "")];
        assert_eq!(moved(TEXT, &line, &[1, 2, 3]), [None, Some(1), Some(2)]);
        // With the line break before it: the last line of a text is deleted so.
        assert_eq!(
            moved("one\nfoo(1)\nfoo(2)", &[(10, 17, "")], &[1, 2]),
            [Some(1), None]
        );
        assert_eq!(moved(TEXT, &[(0, TEXT.len(), "")], &[0, 2]), [None, None]);
    }

    #[test]
    fn joined_lines_are_one() {
        let end = at("add(1);") + 7;
        let join = [(end, end + 5, " ")];
        assert_eq!(moved(TEXT, &join, &[1, 2, 3]), [Some(1), Some(1), Some(2)]);
    }

    #[test]
    fn a_doubled_line_keeps_the_first() {
        let end = at("add(1);") + 7;
        let copy = [(end, end, "\n    let sum = add(1);")];
        assert_eq!(moved(TEXT, &copy, &[1, 2]), [Some(1), Some(3)]);
    }

    /// A text that comes whole, as from a formatter or an agent.
    #[test]
    fn a_rewritten_text_keeps_the_lines_of_its_code() {
        let new = "use std::fmt;\n\nfn total() -> u32 {\n  let sum = add(1);\n  let tax = sum * 20;\n  log(tax);\n  sum + tax\n}\n";
        let lines = moved(TEXT, &[(0, TEXT.len(), new)], &[0, 1, 2, 3, 4]);
        assert_eq!(lines, [Some(2), Some(3), Some(4), Some(6), Some(7)]);
        // And back: undo.
        let back = moved(new, &[(0, new.len(), TEXT)], &[2, 3, 4, 5, 6]);
        assert_eq!(back, [Some(0), Some(1), Some(2), None, Some(3)]);
    }

    /// The smallest difference may start inside a line that isn't the changed one.
    #[test]
    fn a_line_like_the_next_one_doesnt_take_its_place() {
        let old = "    foo(2);\n    bar();\n";
        let insert = [(8, 8, "1);\n    foo(")];
        assert_eq!(moved(old, &insert, &[0, 1]), [Some(1), Some(2)]);
    }

    #[test]
    fn swapped_lines_are_found() {
        let swapped =
            "fn total() {\n    let tax = sum * 2;\n    let sum = add(1);\n    sum + tax\n}\n";
        let lines = moved(TEXT, &[(0, TEXT.len(), swapped)], &[1, 2, 3]);
        assert_eq!(lines, [Some(2), Some(1), Some(3)]);
    }

    #[test]
    fn several_edits_at_once_add_up() {
        let edits = [(0, 0, "// one\n"), (at("let tax"), at("let tax"), "\n    ")];
        assert_eq!(
            moved(TEXT, &edits, &[0, 1, 2, 3]),
            [Some(1), Some(2), Some(4), Some(5)]
        );
    }

    #[test]
    fn a_line_is_rewritten_when_its_words_are() {
        let (old, new) = (Rope::from_str("  a = 1\nb"), Rope::from_str("a = 1\nc"));
        assert!(!rewritten(&old, 0, &new, 0));
        assert!(rewritten(&old, 1, &new, 1));
        assert!(rewritten(&old, 1, &new, 9));
    }

    #[test]
    fn a_bracket_isnt_the_line_that_was_deleted() {
        let old = "fn go() {\n    if ready { run(); }\n    stop();\n}\n";
        let new = "fn go() {\n    while busy {\n        rest();\n    }\n    stop();\n}\n";
        let lines = moved(old, &[(0, old.len(), new)], &[0, 1, 2]);
        assert_ne!(lines[1], Some(3));
        assert_eq!((lines[0], lines[2]), (Some(0), Some(4)));
        // Only a bracket came in its place.
        let (old, new) = ("a();\nif ready { run(); }\nb();\n", "a();\n}\nb();\n");
        assert_eq!(moved(old, &[(0, old.len(), new)], &[1, 2]), [None, Some(2)]);
        assert_eq!(likeness("}", "if ready { run(); }"), 0.);
        assert!(likeness("run(1);", "run(1); // and the rest of a long line") < LIKENESS);
    }

    /// A rope ends lines with more than `\n`.
    #[test]
    fn rare_line_breaks_keep_the_order() {
        for end in [
            '\n', '\r', '\u{B}', '\u{C}', '\u{85}', '\u{2028}', '\u{2029}',
        ] {
            let old = format!("one();\n{end}two();\nthree();\n");
            let new = format!("zero();\n{old}");
            let lines = moved(&old, &[(0, old.chars().count(), &new)], &[0, 1, 2, 3]);
            assert_eq!(lines, [Some(1), Some(2), Some(3), Some(4)], "{end:?}");
        }
        // The deletion makes one break of two.
        assert_eq!(
            moved("\rrun();\r\n\tstop();", &[(1, 8, "")], &[0, 2]),
            [Some(0), Some(1)]
        );
    }

    /// A long text comes whole: the work grows with the text, not with its square. The size is the
    /// check: looking the change through once for every line, this took minutes.
    #[test]
    fn a_long_text_is_followed_in_one_pass() {
        const LINES: usize = 60_000;
        let line = |n: usize, indent: &str| format!("{indent}let value_{n} = {n};\n");
        let old: String = (0..LINES).map(|n| line(n, "    ")).collect();
        let new: String = (0..LINES).map(|n| line(n, "  ")).collect();
        let new = format!("use one;\n{new}use two;\n");
        let asked: Vec<usize> = (0..300).map(|n| n * 200).collect();
        let lines = moved(&old, &[(0, old.len(), &new)], &asked);
        assert!(
            lines
                .iter()
                .zip(&asked)
                .all(|(now, was)| *now == Some(was + 1))
        );
    }
}
