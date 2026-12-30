//! From a configuration to what is started: tests with their results, or a program in a terminal.

mod enums {
    pub(super) mod prepared;
}

mod implementations {
    pub(super) mod failures;
    pub(super) mod preparing;
}

pub(crate) use enums::prepared::Prepared;
pub(crate) use implementations::failures::explain;
pub(crate) use implementations::preparing::prepare;
