/// A frame of a stack, while the program stands. Not the adapter's number: those of several
/// processes would meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FrameId(pub u64);
