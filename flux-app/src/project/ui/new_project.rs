//! "Start a New Project" (release 0.10.0): the name, the folder, the preset and the first task on the left, the files it
//! will write on the right.

/// The structs, one per file.
mod structs {
    pub(super) mod new_project_form;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    mod new_project_form;
}

pub(crate) use structs::new_project_form::NewProjectForm;
