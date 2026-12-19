/// The button pressed and the "Don't ask again" checkbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogAnswer {
    pub button: usize,
    pub dont_ask_again: bool,
}
