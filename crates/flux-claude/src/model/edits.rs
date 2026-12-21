//! File edit proposals and revert helpers (re-exported from [`flux_agent::edits`]).

pub use flux_agent::edits::{
    EditProposal, is_edit_tool, proposal, proposed_text, reverted_text, updated_input,
};

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn edits_apply_once_or_everywhere() {
        let one = json!({ "file_path": "/a", "old_string": "x", "new_string": "y" });
        assert_eq!(
            proposed_text("Edit", &one, Some("x + z")),
            Ok("y + z".into())
        );
        assert!(proposed_text("Edit", &one, Some("x + x")).is_err());

        let all =
            json!({ "file_path": "/a", "old_string": "x", "new_string": "y", "replace_all": true });
        assert_eq!(
            proposed_text("Edit", &all, Some("x + x")),
            Ok("y + y".into())
        );

        let multi = json!({
            "file_path": "/a",
            "edits": [
                { "old_string": "a", "new_string": "A" },
                { "old_string": "b", "new_string": "B" },
            ],
        });
        assert_eq!(
            proposed_text("MultiEdit", &multi, Some("a b")),
            Ok("A B".into())
        );

        let write = json!({ "file_path": "/a", "content": "new" });
        assert_eq!(proposed_text("Write", &write, None), Ok("new".into()));
    }

    #[test]
    fn an_unchanged_proposal_keeps_the_input() {
        let input = json!({ "file_path": "/a", "old_string": "red", "new_string": "blue" });
        assert_eq!(
            updated_input("Edit", &input, Some("red\n"), Some("blue\n"), "blue\n"),
            input
        );
        let edited = updated_input("Edit", &input, Some("red\n"), Some("blue\n"), "green\n");
        assert_eq!(edited["old_string"], "red\n");
        assert_eq!(edited["new_string"], "green\n");
    }

    #[test]
    fn an_edit_is_undone_where_its_text_still_is() {
        let input = json!({ "file_path": "/a", "old_string": "red", "new_string": "blue" });
        assert_eq!(
            reverted_text("Edit", &input, "header\nblue\nfooter"),
            Ok("header\nred\nfooter".into())
        );
        assert!(reverted_text("Edit", &input, "blue and blue").is_err());
        assert!(reverted_text("Edit", &input, "green").is_err());
    }
}
