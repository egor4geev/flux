//! What the runners print, read into the events of a run.

mod traits {
    pub(super) mod run_parser;
}

mod structs {
    pub(super) mod cargo_parser;
}

mod implementations {
    mod cargo_parser;
    pub(super) mod choosing;
}

pub(crate) use implementations::choosing::parser;
use structs::cargo_parser::CargoParser;
pub(crate) use traits::run_parser::RunParser;
