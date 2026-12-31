/// The plain text a program has printed, as far as it is kept. Places in it are counted in bytes from
/// the very beginning of the output: reading goes on from a place whatever has gone since.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Printed {
    pub text: String,
    /// Bytes gone from the beginning: where `text` begins.
    pub gone: usize,
}
