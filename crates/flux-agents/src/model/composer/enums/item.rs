/// A row of the list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Item {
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
