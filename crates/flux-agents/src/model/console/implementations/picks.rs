use crate::model::console::Picks;

impl Picks {
    pub(crate) fn new(questions: usize) -> Self {
        Self {
            step: 0,
            chosen: vec![Vec::new(); questions],
        }
    }
}
