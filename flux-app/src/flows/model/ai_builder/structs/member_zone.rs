use flux_flow::{NodeId, ZoneTone};

/// A group the builder described by its blocks (`"nodes"`); its frame is computed later.
pub(in crate::flows::model::ai_builder) struct MemberZone {
    pub(in crate::flows::model::ai_builder) id: String,
    pub(in crate::flows::model::ai_builder) title: String,
    pub(in crate::flows::model::ai_builder) tone: ZoneTone,
    pub(in crate::flows::model::ai_builder) nodes: Vec<NodeId>,
}
