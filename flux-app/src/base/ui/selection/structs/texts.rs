use crate::base::ui::selection::Text;

/// The texts of a message as drawn last, by the frame (the transcript's draw count) they were
/// drawn in: a new frame starts the list over.
#[derive(Default)]
pub struct Texts {
    pub(in crate::base::ui::selection) frame: u64,
    pub(in crate::base::ui::selection) texts: Vec<Text>,
}
