//! Tracking and advancing snippet tab stops (`$1` → `$2` → `$0`) as the user types and presses Tab.

use std::ops::Range;

use flux_core::{Assoc, ChangeSet, Range as Cursor, Selection};

use crate::model::completion::SnippetSession;

impl SnippetSession {
    /// Builds a session when a snippet has at least two tab stops (`$1` plus at least one later
    /// stop such as `$2` or `$0`). `placed` holds the starting character offset of each cursor's
    /// inserted snippet body in the post-edit document.
    pub(in crate::model::completion) fn new(
        placed: &[Option<usize>],
        primary_index: usize,
        tabstops: &[Range<usize>],
    ) -> Option<Self> {
        if tabstops.len() < 2 {
            return None;
        }
        let primary_at = (*placed.get(primary_index)?)?;
        let first = &tabstops[0];
        let active = primary_at + first.start..primary_at + first.end;
        let mut cursor_offsets = Vec::new();
        let mut mapped_primary = 0;
        for (i, offset) in placed.iter().enumerate() {
            if let Some(at) = offset {
                if i == primary_index {
                    mapped_primary = cursor_offsets.len();
                }
                cursor_offsets.push(*at);
            }
        }
        let remaining = tabstops[1..]
            .iter()
            .map(|stop| {
                cursor_offsets
                    .iter()
                    .map(|at| at + stop.start..at + stop.end)
                    .collect()
            })
            .collect();
        Some(Self {
            active,
            remaining,
            primary_index: mapped_primary,
        })
    }

    /// Maps the active and remaining tab stops through a document change.
    pub fn apply_changes(&mut self, changes: &ChangeSet) {
        let start = changes.map_pos(self.active.start, Assoc::Before);
        let end = changes.map_pos(self.active.end, Assoc::After).max(start);
        self.active = start..end;
        for stop in &mut self.remaining {
            for range in stop {
                let s = changes.map_pos(range.start, Assoc::After);
                let e = changes.map_pos(range.end, Assoc::After).max(s);
                *range = s..e;
            }
        }
    }

    /// Whether the primary selection still lies within the active tab stop.
    pub fn contains_selection(&self, selection: &Selection) -> bool {
        let primary = selection.primary();
        self.active.start <= primary.from() && primary.to() <= self.active.end
    }

    /// Moves to the next tab stop, returning the new selection and whether the session has more
    /// stops remaining (`false` means the final `$0` stop was reached and the session should end).
    pub fn advance(&mut self, doc_len: usize) -> Option<(Selection, bool)> {
        if self.remaining.is_empty() {
            return None;
        }
        let next = self.remaining.remove(0);
        let primary = next.get(self.primary_index).cloned()?;
        self.active = primary.start.min(doc_len)..primary.end.min(doc_len);
        let ranges = next
            .into_iter()
            .map(|r| Cursor::new(r.start.min(doc_len), r.end.min(doc_len)))
            .collect();
        let selection = Selection::new(ranges, self.primary_index);
        Some((selection, !self.remaining.is_empty()))
    }
}

#[cfg(test)]
mod tests {
    use flux_core::{Rope, Selection, edit};
    use flux_lsp::lsp_types::{CompletionItem, InsertTextFormat};

    use crate::model::completion::{ItemEdit, Mode, Origin, Target, accept_with_session};

    fn accept_snippet(
        initial: &str,
        word_start: usize,
        cursor: usize,
        snippet_src: &str,
        indent_unit: &str,
    ) -> (
        Rope,
        Selection,
        Option<crate::model::completion::SnippetSession>,
    ) {
        let mut text = Rope::from_str(initial);
        let origin = Origin::new(text.clone());
        let selection = Selection::point(cursor);
        let lsp = CompletionItem {
            label: "snip".into(),
            insert_text: Some(snippet_src.into()),
            insert_text_format: Some(InsertTextFormat::SNIPPET),
            ..Default::default()
        };
        let edit_spec = ItemEdit::new(&lsp, &text);
        let parsed = flux_lsp::snippet::parse(&edit_spec.text);
        let target = Target {
            text: &text,
            selection: &selection,
            word_start,
            origin: &origin,
            indent_unit,
            line_ending: "\n",
        };
        let (tx, session) =
            accept_with_session(&edit_spec, Some(parsed), &[], Mode::Insert, &target);
        tx.changes.apply(&mut text);
        (text, tx.selection.unwrap(), session)
    }

    #[test]
    fn tab_advances_through_anchor_href_text_and_final_stop() {
        // Emmet `a` snippet: `<a href="$1">$2</a>$0`.
        let (mut text, mut sel, session) =
            accept_snippet("a", 0, 1, "<a href=\"$1\">$2</a>$0", "  ");
        assert_eq!(text, "<a href=\"\"></a>");
        assert_eq!(sel.primary(), flux_core::Range::point(9));
        let mut session = session.expect("multi-stop snippet creates session");

        // Type URL inside `$1`.
        let tx = edit::insert_text(&text, &sel, "https://flux.dev");
        tx.changes.apply(&mut text);
        sel = tx.selection.unwrap();
        session.apply_changes(&tx.changes);
        assert!(session.contains_selection(&sel));
        assert_eq!(text, "<a href=\"https://flux.dev\"></a>");

        // Tab jumps to `$2` (inside link text).
        let (next_sel, more) = session.advance(text.len_chars()).unwrap();
        assert!(more);
        sel = next_sel;
        assert_eq!(sel.primary(), flux_core::Range::point(27));

        // Type link label inside `$2`.
        let tx = edit::insert_text(&text, &sel, "Flux");
        tx.changes.apply(&mut text);
        sel = tx.selection.unwrap();
        session.apply_changes(&tx.changes);
        assert!(session.contains_selection(&sel));
        assert_eq!(text, "<a href=\"https://flux.dev\">Flux</a>");

        // Tab jumps to `$0` (after `</a>`) and ends the session.
        let (next_sel, more) = session.advance(text.len_chars()).unwrap();
        assert!(!more);
        assert_eq!(next_sel.primary(), flux_core::Range::point(35));
    }

    #[test]
    fn placeholders_and_leaving_active_stop() {
        let (mut text, mut sel, session) = accept_snippet(
            "for",
            0,
            3,
            "for ${1:item} in ${2:items} {\n\t$0\n}",
            "    ",
        );
        assert_eq!(text, "for item in items {\n    \n}");
        assert_eq!(sel.primary(), flux_core::Range::new(4, 8));
        let mut session = session.expect("session");

        // Replace `${1:item}` with `x`.
        let tx = edit::insert_text(&text, &sel, "x");
        tx.changes.apply(&mut text);
        sel = tx.selection.unwrap();
        session.apply_changes(&tx.changes);
        assert!(session.contains_selection(&sel));
        assert_eq!(text, "for x in items {\n    \n}");

        // Tab selects `${2:items}`.
        let (next_sel, more) = session.advance(text.len_chars()).unwrap();
        assert!(more);
        assert_eq!(next_sel.primary(), flux_core::Range::new(9, 14));
        assert_eq!(text.slice(9..14), "items");

        // Moving the cursor outside the active stop invalidates the session.
        assert!(!session.contains_selection(&Selection::point(0)));

        // Final Tab jumps to `$0` inside the indented body.
        let (final_sel, more) = session.advance(text.len_chars()).unwrap();
        assert!(!more);
        assert_eq!(final_sel.primary(), flux_core::Range::point(21));
    }

    #[test]
    fn auto_pairs_inside_active_snippet_stop_preserve_tab_advance() {
        // Snippet `call($1, $2)$0`: type `"hi"` and `(x)` with auto-pairing inside `$1`, then Tab.
        let (mut text, mut sel, session) = accept_snippet("call", 0, 4, "call($1, $2)$0", "    ");
        assert_eq!(text, "call(, )");
        let mut session = session.expect("snippet session");

        for ch in ["\"", "h", "i", "\""] {
            let tx = crate::pairs::type_pair(&text, &sel, ch, Some("cpp"), None)
                .unwrap_or_else(|| edit::insert_text(&text, &sel, ch));
            if !tx.changes.is_empty() {
                tx.changes.apply(&mut text);
                session.apply_changes(&tx.changes);
            }
            sel = tx.selection.unwrap();
            assert!(session.contains_selection(&sel), "after typing {ch:?}");
        }
        assert_eq!(text, "call(\"hi\", )");

        // Tab jumps cleanly to `$2`.
        let (next_sel, more) = session.advance(text.len_chars()).unwrap();
        assert!(more);
        sel = next_sel;
        assert_eq!(sel.primary(), flux_core::Range::point(11));

        // Type `(1)` with auto-pair + skip inside `$2`, then Tab to `$0`.
        for ch in ["(", "1", ")"] {
            let tx = crate::pairs::type_pair(&text, &sel, ch, Some("cpp"), None)
                .unwrap_or_else(|| edit::insert_text(&text, &sel, ch));
            if !tx.changes.is_empty() {
                tx.changes.apply(&mut text);
                session.apply_changes(&tx.changes);
            }
            sel = tx.selection.unwrap();
            assert!(session.contains_selection(&sel), "after typing {ch:?}");
        }
        assert_eq!(text, "call(\"hi\", (1))");

        let (final_sel, more) = session.advance(text.len_chars()).unwrap();
        assert!(!more);
        assert_eq!(
            final_sel.primary(),
            flux_core::Range::point(text.len_chars())
        );
    }
}
