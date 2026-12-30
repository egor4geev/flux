//! The files that say how a project is built and run.

mod structs {
    pub(super) mod cargo_package;
    pub(super) mod cargo_target;
    pub(super) mod make_rule;
    pub(super) mod python_project;
}

mod implementations {
    pub(super) mod cargo_package;
    pub(super) mod files;
    pub(super) mod make;
    pub(super) mod node;
    pub(super) mod python_project;
}

pub(in crate::model) use implementations::files::{
    children, dirs, folders, in_library, json, manifest, read, relative,
};
pub(in crate::model) use implementations::make::{MAKEFILES, is_phony, make_kind, make_rules};
pub(in crate::model) use implementations::node::{package_manager, script_kind, script_names};
pub(in crate::model) use structs::cargo_package::CargoPackage;
pub(in crate::model) use structs::cargo_target::CargoTarget;
pub(in crate::model) use structs::make_rule::MakeRule;
pub(in crate::model) use structs::python_project::PythonProject;
