/// Where an element sits: it decides its insets and how it takes space.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::plugins::ui::view) enum Parent {
    Root,
    Column,
    Row,
}
