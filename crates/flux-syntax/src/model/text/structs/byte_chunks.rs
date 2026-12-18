use flux_core::Rope;

pub(crate) struct ByteChunks<'a> {
    pub(in crate::model::text) text: &'a Rope,
    pub(in crate::model::text) pos: usize,
    pub(in crate::model::text) end: usize,
}
