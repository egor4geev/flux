/// Who printed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputKind {
    Stdout,
    Stderr,
    /// The adapter, a breakpoint with a message, `console.log` of a debugger.
    Console,
    /// The adapter, and it wants it read.
    Important,
    /// The build before the program.
    Build,
}
