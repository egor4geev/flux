use crate::api::{TestLaunch, TestRunner};
use crate::model::parsing::{
    CargoParser, GoParser, JsParser, NodeParser, Paths, PytestParser, Stream,
};

pub(crate) fn parser(launch: &TestLaunch) -> Stream {
    let paths = Paths::new(launch);
    Stream {
        go: launch.runner == TestRunner::Go,
        failed: Default::default(),
        paths,
        parser: match launch.runner {
            TestRunner::Go => Box::new(GoParser::new(launch)),
            TestRunner::Vitest | TestRunner::Jest => Box::new(JsParser::new(launch)),
            TestRunner::Pytest => Box::new(PytestParser::new(launch)),
            TestRunner::Node => Box::new(NodeParser::new(launch)),
            TestRunner::Cargo => Box::new(CargoParser::for_launch(launch)),
        },
    }
}
