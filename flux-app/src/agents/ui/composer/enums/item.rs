/// A row of the list.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::agents::ui::composer) enum Item {
    File {
        path: String,
        positions: Vec<usize>,
    },
    Command {
        name: String,
        hint: Option<String>,
        description: String,
        positions: Vec<usize>,
    },
}
