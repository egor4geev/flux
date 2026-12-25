/// What a dialog is about, by the color of its icon.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SheetTone {
    /// Something to do, with its choices.
    #[default]
    Action,
    /// A question, or something in the way: changes that would be lost, a rejected push.
    Question,
    /// It didn't work.
    Error,
}
