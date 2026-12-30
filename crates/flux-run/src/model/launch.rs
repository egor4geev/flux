//! Starting tests: which runner a command is, what it needs to tell its results, and how it is
//! asked for some of the tests only.

mod implementations {
    pub(super) mod cargo;
    pub(super) mod test_launch;
}

pub use implementations::test_launch::test_launch;
