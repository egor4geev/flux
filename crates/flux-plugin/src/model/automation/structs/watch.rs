/// RAII guard for an instance watching automation events.
pub(crate) struct Watch {
    pub(in crate::model::automation) id: u64,
}
