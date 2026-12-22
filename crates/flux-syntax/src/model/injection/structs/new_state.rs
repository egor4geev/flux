pub(in crate::model::injection) struct NewState {
    /// The old layer it continues (the same language): its tree, its embedded layers.
    pub(in crate::model::injection) origin: Option<usize>,
    /// It is to be parsed.
    pub(in crate::model::injection) parse: bool,
    /// It was parsed by this job: the layers in it are looked for again.
    pub(in crate::model::injection) parsed: bool,
}
