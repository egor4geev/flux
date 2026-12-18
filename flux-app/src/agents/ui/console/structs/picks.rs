/// A question card's answers in the console so far.
pub(in crate::agents::ui::console) struct Picks {
    pub(in crate::agents::ui::console) step: usize,
    pub(in crate::agents::ui::console) chosen: Vec<Vec<usize>>,
}
