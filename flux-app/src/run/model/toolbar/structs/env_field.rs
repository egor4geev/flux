/// A variable in the form.
#[derive(Clone, Debug, Default)]
pub(crate) struct EnvField {
    pub(crate) key: String,
    pub(crate) value: String,
    /// Which variable of the configuration it was: its value may hold line breaks a field can't show.
    pub(crate) origin: Option<usize>,
}
