//! What the runners print, read into the events of a run.

mod traits {
    pub(super) mod run_parser;
}

mod structs {
    pub(super) mod cargo_parser;
    pub(super) mod go_parser;
    pub(super) mod js_parser;
    pub(super) mod named_place;
    pub(super) mod node_parser;
    pub(super) mod paths;
    pub(super) mod pytest_parser;
    pub(super) mod stream;
}

mod implementations {
    mod cargo_parser;
    pub(super) mod choosing;
    #[cfg(test)]
    mod fixtures;
    mod go_parser;
    mod js_parser;
    mod node_parser;
    mod paths;
    mod pytest_parser;
    mod stream;
    pub(super) mod terminal;
}

pub(crate) use implementations::choosing::parser;
pub(crate) use implementations::terminal::clean;
use structs::cargo_parser::CargoParser;
use structs::go_parser::GoParser;
use structs::js_parser::JsParser;
use structs::named_place::NamedPlace;
use structs::node_parser::NodeParser;
use structs::paths::Paths;
use structs::pytest_parser::PytestParser;
use structs::stream::Stream;
pub(crate) use traits::run_parser::RunParser;
