use flux_base::region_guard;

/// The block of the country check in force (part «Флаг страны»): why, and whether the country is
/// being checked again.
pub(in crate::ui::transcript) struct LiveBlock {
    pub(in crate::ui::transcript) refusal: region_guard::Refusal,
    pub(in crate::ui::transcript) checking: bool,
}
