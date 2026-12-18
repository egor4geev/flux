use flux_agent::session::Question;

use crate::agents::ui::console::QuickQuestion;

impl QuickQuestion {
    pub(in crate::agents::ui::console) fn current(&self) -> &Question {
        &self.questions[self.step]
    }
}
