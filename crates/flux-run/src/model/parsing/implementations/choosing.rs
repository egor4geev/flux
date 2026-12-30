use crate::api::{TestLaunch, TestRunner};
use crate::model::parsing::{CargoParser, RunParser};

/// What reads the output of `launch`.
pub(crate) fn parser(launch: &TestLaunch) -> Box<dyn RunParser> {
    match launch.runner {
        TestRunner::Cargo
        | TestRunner::Go
        | TestRunner::Node
        | TestRunner::Vitest
        | TestRunner::Jest
        | TestRunner::Pytest => Box::new(CargoParser::new(&launch.root)),
    }
}
