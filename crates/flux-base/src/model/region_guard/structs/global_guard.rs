use gpui::Entity;

use crate::model::region_guard::RegionGuard;

pub(in crate::model::region_guard) struct GlobalGuard(
    pub(in crate::model::region_guard) Entity<RegionGuard>,
);
