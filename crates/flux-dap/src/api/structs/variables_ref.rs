/// Variables that can be asked for, while the program stands. Not the adapter's number: those of
/// several processes would meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VariablesRef(pub u64);
