/// The program that runs the tests: how it is asked for some of them and how its output reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TestRunner {
    Cargo,
    Go,
    /// `node --test`.
    Node,
    Vitest,
    Jest,
    Pytest,
}
