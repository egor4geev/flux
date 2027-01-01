/// Whether the adapter starts the program or comes to one that runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StartKind {
    #[default]
    Launch,
    Attach,
}
