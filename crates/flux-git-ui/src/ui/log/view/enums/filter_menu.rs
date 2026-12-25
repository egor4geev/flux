/// A filter of the bar.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::ui::log::view) enum FilterMenu {
    Repo,
    Branch,
    User,
    Date,
    Paths,
}
