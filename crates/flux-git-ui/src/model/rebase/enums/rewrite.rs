/// What a rewrite is, for its notifications.
#[derive(Debug, Clone)]
pub(crate) enum Rewrite {
    Interactive { count: usize },
    Reword,
    Meld { squash: bool, count: usize },
    Drop { count: usize },
}
