use flux_core::{Assoc, Rope};

use crate::editor::ui::completion::Origin;

impl Origin {
    pub(in crate::editor::ui::completion) fn new(text: Rope) -> Self {
        Self {
            text,
            changes: Vec::new(),
        }
    }

    pub(in crate::editor::ui::completion) fn map(&self, pos: usize, assoc: Assoc) -> usize {
        self.changes
            .iter()
            .fold(pos, |pos, changes| changes.map_pos(pos, assoc))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::ui::completion::additional_transaction;
    use flux_core::ChangeSet;

    #[test]
    fn late_additional_edits_follow_the_text() {
        // The import arrives after "HashMap" was accepted and "::" typed: positions before the
        // cursor are unaffected, edits at the end of the document move with it.
        let origin_text = Rope::from_str("x\nHashM");
        let mut origin = Origin::new(origin_text.clone());
        origin.changes.push(ChangeSet::from_changes(
            7,
            [(2, 7, Some("HashMap::".to_string()))],
        ));
        let text = Rope::from_str("x\nHashMap::");
        let edits = vec![
            (0..0, "use std::collections::HashMap;\n".to_string()),
            (7..7, "\n// end".to_string()),
        ];
        let tx = additional_transaction(&text, &edits, &origin, "\n").unwrap();
        let mut result = text.clone();
        tx.changes.apply(&mut result);
        assert_eq!(
            result.to_string(),
            "use std::collections::HashMap;\nx\nHashMap::\n// end"
        );
    }
}
