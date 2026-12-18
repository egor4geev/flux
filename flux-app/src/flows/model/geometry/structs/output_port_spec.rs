use crate::flows::model::geometry::PortTone;

/// Output port specification computed for a [`Node`].
///
/// [`Node`]: flux_flow::Node
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OutputPortSpec {
    pub id: String,
    pub tone: PortTone,
}
