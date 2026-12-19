/// What a rewrite is, for its notifications.
#[derive(Debug, Clone)]
pub(in crate::git) enum Rewrite {
    Interactive { count: usize },
    Reword,
    Meld { squash: bool, count: usize },
    Drop { count: usize },
}
