use crate::model::parsing::{Paths, RunParser};
pub(crate) struct Stream {
    pub(in crate::model::parsing) go: bool,
    pub(in crate::model::parsing) failed: std::collections::HashSet<crate::TestId>,
    pub(in crate::model::parsing) parser: Box<dyn RunParser>,
    pub(in crate::model::parsing) paths: Paths,
}
