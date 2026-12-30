use super::super::enums::test_runner::TestRunner;

impl TestRunner {
    /// Between the names on the way to a test, as its people write it.
    pub fn separator(self) -> &'static str {
        match self {
            Self::Cargo => "::",
            Self::Go | Self::Node | Self::Vitest | Self::Jest | Self::Pytest => " › ",
        }
    }
}
