/// A part of the panel. The wide one has two at a time, side by side; the narrow one has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::debug::ui::panel) enum Pane {
    Values,
    Stack,
    Breakpoints,
    Console,
}
