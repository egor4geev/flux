use gpui::Entity;

use crate::base::model::region_guard::RegionGuard;

pub(in crate::base::model::region_guard) struct GlobalGuard(
    pub(in crate::base::model::region_guard) Entity<RegionGuard>,
);
