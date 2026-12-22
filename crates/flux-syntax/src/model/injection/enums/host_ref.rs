/// What layers are looked into: the document or one of the new layers.
#[derive(Clone, Copy)]
pub(in crate::model::injection) enum HostRef {
    Document,
    Layer(usize),
}
