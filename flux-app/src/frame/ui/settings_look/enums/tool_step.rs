/// What a key does with a tool on the scheme of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::frame::ui::settings_look) enum ToolStep {
    Up,
    Down,
    ToLeft,
    ToRight,
    Hide,
}
