use crate::agents::ui::console::Picks;

impl Picks {
    pub(in crate::agents::ui::console) fn new(questions: usize) -> Self {
        Self {
            step: 0,
            chosen: vec![Vec::new(); questions],
        }
    }
}
