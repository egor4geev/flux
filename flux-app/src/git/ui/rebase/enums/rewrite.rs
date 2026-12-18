/// What a rewrite is, for its notifications.
#[derive(Debug, Clone)]
pub(in crate::git::ui::rebase) enum Rewrite {
    Interactive { count: usize },
    Reword,
    Meld { squash: bool, count: usize },
    Drop { count: usize },
}
