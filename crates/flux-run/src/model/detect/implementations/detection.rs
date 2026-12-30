use std::path::Path;

use crate::model::detect::implementations::{cargo, cmake, go, make, node, python};
use crate::{RunConfig, load_project_file};

pub fn load_all(root: &Path) -> Vec<RunConfig> {
    let mut out = load_project_file(root).unwrap_or_default().configs;
    out.extend(detect_project(root));
    out
}

pub fn detect_project(root: &Path) -> Vec<RunConfig> {
    let mut out = Vec::new();
    if root.is_dir() {
        cargo::cargo(root, &mut out);
        node::node(root, &mut out);
        python::python(root, &mut out);
        go::go(root, &mut out);
        cmake::cmake(root, &mut out);
        make::make(root, &mut out);
    }
    out
}
