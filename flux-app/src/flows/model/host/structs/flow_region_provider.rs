use crate::flows::model::host::FlowHostMirrors;

pub(in crate::flows) struct FlowRegionProvider {
    pub(in crate::flows) mirrors: FlowHostMirrors,
}
