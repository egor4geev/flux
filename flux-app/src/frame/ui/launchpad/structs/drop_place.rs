use crate::base::settings::ToolZone;

/// Where a dragged button would land: the zone and the place among its buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropPlace {
    pub zone: ToolZone,
    pub index: usize,
}
