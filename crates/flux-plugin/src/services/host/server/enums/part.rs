/// A piece of a streamed answer.
pub(in crate::services::host::server) enum Part {
    Chunk(Vec<u8>),
    End,
}
