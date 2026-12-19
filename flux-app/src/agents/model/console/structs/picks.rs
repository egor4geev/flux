/// A question card's answers in the console so far.
pub(in crate::agents) struct Picks {
    pub(in crate::agents) step: usize,
    pub(in crate::agents) chosen: Vec<Vec<usize>>,
}
