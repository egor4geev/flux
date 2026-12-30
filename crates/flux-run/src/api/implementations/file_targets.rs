use super::super::structs::file_targets::FileTargets;
use super::super::structs::run_target::RunTarget;

impl FileTargets {
    /// What the line stands in: the test, else the smallest group around it, the program. Outside
    /// of them, all the tests of the file.
    pub fn at(&self, line: usize) -> Option<&RunTarget> {
        self.targets
            .iter()
            .filter(|target| (target.line..=target.end).contains(&line))
            .min_by_key(|target| target.end - target.line)
            .or(self.all_tests.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{RunConfig, TargetKind, TestId};

    fn target(name: &str, line: usize, end: usize) -> RunTarget {
        RunTarget {
            line,
            end,
            kind: TargetKind::Test,
            name: name.into(),
            test: Some(TestId::new("src/lib.rs", [name])),
            config: RunConfig::new_project(name, name),
        }
    }

    #[test]
    fn the_smallest_around_the_line_then_the_whole_file() {
        let mut file = FileTargets {
            targets: vec![target("tests", 4, 20), target("reads", 8, 12)],
            all_tests: Some(target("lib.rs", 0, 0)),
        };
        let name = |file: &FileTargets, line| file.at(line).map(|target| target.name.clone());
        assert_eq!(name(&file, 8).as_deref(), Some("reads"));
        assert_eq!(name(&file, 12).as_deref(), Some("reads"));
        assert_eq!(name(&file, 13).as_deref(), Some("tests"));
        assert_eq!(name(&file, 21).as_deref(), Some("lib.rs"));
        file.all_tests = None;
        assert_eq!(name(&file, 21), None);
    }
}
