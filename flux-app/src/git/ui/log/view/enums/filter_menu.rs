/// Which filter menu is open.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::git::ui::log::view) enum FilterMenu {
    Repo,
    Branch,
    User,
    Date,
}
