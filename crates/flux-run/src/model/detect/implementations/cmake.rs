use std::path::Path;

use super::target::target;
use crate::RunConfig;
use crate::RunKind::*;
use crate::RunLanguage::*;
use crate::model::manifests::read;

pub(super) fn cmake(root: &Path, out: &mut Vec<RunConfig>) {
    let label = "CMakeLists.txt";
    let Some(text) = read(root, label) else {
        return;
    };
    out.push(target(
        Cpp,
        label,
        "CMake: build",
        Script,
        "cmake --build build",
    ));
    if text.lines().any(|l| {
        l.split_once('(').is_some_and(|(s, _)| {
            matches!(
                s.trim().to_ascii_lowercase().as_str(),
                "enable_testing" | "add_test"
            )
        })
    }) {
        out.push(target(
            Cpp,
            label,
            "CTest",
            Test,
            "ctest --test-dir build --output-on-failure",
        ))
    }
}
