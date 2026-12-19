use crate::agents::model::console::Picks;

impl Picks {
    pub(in crate::agents) fn new(questions: usize) -> Self {
        Self {
            step: 0,
            chosen: vec![Vec::new(); questions],
        }
    }
}
