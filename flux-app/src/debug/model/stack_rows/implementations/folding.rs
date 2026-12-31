use std::collections::HashSet;

use flux_dap::{FrameId, StackFrame};

use crate::debug::model::stack_rows::{StackRow, ThreadCalls};

/// So many calls of libraries in a row are still shown one by one.
const SHOWN: usize = 3;

/// The rows of `threads`. Calls of libraries that follow each other are folded into one row; never
/// the innermost call, where the program stands, nor `selected`. `unfolded` — the folds the user has
/// opened, by the names of their first calls: after a step the calls are others, the names are not.
pub(crate) fn stack_rows(
    threads: &[ThreadCalls<'_>],
    selected: Option<FrameId>,
    unfolded: &HashSet<String>,
) -> Vec<StackRow> {
    let mut rows = Vec::new();
    for (thread, shown) in threads.iter().enumerate() {
        rows.push(StackRow::Thread(thread));
        if !shown.open {
            continue;
        }
        let mut call = 0;
        while call < shown.calls.len() {
            let count = match call {
                0 => 0,
                _ => libraries(&shown.calls[call..]),
            };
            let folded = &shown.calls[call..call + count];
            let is_open = count <= SHOWN
                || unfolded.contains(&folded[0].name)
                || folded.iter().any(|frame| Some(frame.id) == selected);
            if is_open {
                let next = call + count.max(1);
                rows.extend((call..next).map(|call| StackRow::Call { thread, call }));
                call = next;
            } else {
                rows.push(StackRow::Libraries {
                    thread,
                    from: call,
                    count,
                });
                call += count;
            }
        }
        if shown.more {
            rows.push(StackRow::More(thread));
        }
    }
    rows
}

/// How many of the first calls are of libraries. The lines between calls belong to those around.
fn libraries(calls: &[StackFrame]) -> usize {
    let end = (calls.iter())
        .position(|frame| !frame.library && !frame.label)
        .unwrap_or(calls.len());
    let labels = calls[..end].iter().rev().take_while(|frame| frame.label);
    match calls.first().is_some_and(|frame| frame.library) {
        true => end - labels.count(),
        false => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `m` — the project's call, `l` — a library's, `-` — a line between them.
    fn calls(kinds: &str) -> Vec<StackFrame> {
        (kinds.chars().enumerate())
            .map(|(index, kind)| StackFrame {
                id: FrameId(index as u64),
                name: format!("call{index}"),
                place: None,
                source: None,
                library: kind == 'l',
                label: kind == '-',
            })
            .collect()
    }

    /// The rows of one open thread, in the same letters; a fold is its count.
    fn shown(kinds: &str, selected: Option<u64>, unfolded: &[u64]) -> String {
        let calls = calls(kinds);
        let thread = ThreadCalls {
            calls: &calls,
            more: false,
            open: true,
        };
        let unfolded = unfolded.iter().map(|call| format!("call{call}")).collect();
        (stack_rows(&[thread], selected.map(FrameId), &unfolded)
            .into_iter()
            .skip(1))
        .map(|row| match row {
            StackRow::Call { call, .. } => kinds[call..call + 1].to_string(),
            StackRow::Libraries { count, .. } => count.to_string(),
            row => panic!("{row:?}"),
        })
        .collect()
    }

    #[test]
    fn libraries_in_a_row_are_one_row() {
        assert_eq!(shown("mlllllm", None, &[]), "m5m");
        assert_eq!(shown("mlllm", None, &[]), "mlllm");
        assert_eq!(shown("mm", None, &[]), "mm");
        assert_eq!(shown("", None, &[]), "");
        assert_eq!(shown("mllll", None, &[1]), "mllll");
        assert_eq!(shown("mllllmllll", None, &[1]), "mllllm4");
    }

    #[test]
    fn where_the_program_stands_is_always_seen() {
        assert_eq!(shown("lllllm", None, &[]), "l4m");
        assert_eq!(shown("llllll", Some(3), &[]), "llllll");
        assert_eq!(shown("mllllmllll", Some(8), &[]), "m4mllll");
    }

    #[test]
    fn a_line_between_libraries_is_folded_with_them() {
        assert_eq!(shown("mll-llm", None, &[]), "m5m");
        assert_eq!(shown("mllll-m", None, &[]), "m4-m");
        assert_eq!(shown("m-llllm", None, &[]), "m-4m");
    }

    #[test]
    fn a_closed_thread_is_a_row_and_an_unread_end_is_another() {
        let calls = calls("m");
        let threads = [
            ThreadCalls::default(),
            ThreadCalls {
                calls: &calls,
                more: true,
                open: true,
            },
            ThreadCalls {
                calls: &calls,
                more: true,
                open: false,
            },
        ];
        let call = StackRow::Call { thread: 1, call: 0 };
        assert_eq!(
            stack_rows(&threads, None, &HashSet::new()),
            [
                StackRow::Thread(0),
                StackRow::Thread(1),
                call,
                StackRow::More(1),
                StackRow::Thread(2),
            ]
        );
    }
}
