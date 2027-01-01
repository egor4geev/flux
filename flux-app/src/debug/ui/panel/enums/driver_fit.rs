/// How much is said in the bar of who drives the program. That it is said at all, the steps and the
/// stop button never go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::debug::ui::panel) enum DriverFit {
    /// With the chat's title.
    Whole,
    /// Who drives it.
    Short,
    /// The sign, with the words in its tooltip.
    Sign,
}
