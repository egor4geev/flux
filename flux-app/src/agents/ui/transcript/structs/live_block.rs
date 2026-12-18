use crate::base::region_guard;

/// The block of the country check in force (part «Флаг страны»): why, and whether the country is
/// being checked again.
pub(in crate::agents::ui::transcript) struct LiveBlock {
    pub(in crate::agents::ui::transcript) refusal: region_guard::Refusal,
    pub(in crate::agents::ui::transcript) checking: bool,
}
