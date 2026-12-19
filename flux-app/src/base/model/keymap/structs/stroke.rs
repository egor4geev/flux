/// A keystroke as text: its modifiers and its key. A small parser of its own (rather than gpui's
/// `Keystroke::parse`, which reads `cmd` as the Windows key on Windows) so that macOS keys read the
/// same on every system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::base::model::keymap) struct Stroke {
    pub(in crate::base::model::keymap) control: bool,
    pub(in crate::base::model::keymap) alt: bool,
    pub(in crate::base::model::keymap) shift: bool,
    pub(in crate::base::model::keymap) platform: bool,
    pub(in crate::base::model::keymap) function: bool,
    pub(in crate::base::model::keymap) key: String,
}
