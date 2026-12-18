use crate::model::syntax::InFlight;

impl InFlight {
    pub(in crate::model::syntax) fn is_alive(&self) -> bool {
        self.token.strong_count() > 0
    }
}
