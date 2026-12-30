use std::collections::HashMap;
use std::path::PathBuf;

use crate::api::TestId;

/// `cargo test`: cargo's JSON lines about what it built, its own lines about what it runs, and the
/// output of every test program between them.
pub(in crate::model::parsing) struct CargoParser {
    /// The project's folder, as cargo writes paths.
    pub(in crate::model::parsing) root: PathBuf,
    /// The built test programs by file name: the scope and what people call it.
    pub(in crate::model::parsing) programs: HashMap<String, (String, String)>,
    /// The scope of the program that runs now.
    pub(in crate::model::parsing) scope: String,
    /// The failed test whose output is being read.
    pub(in crate::model::parsing) section: Option<TestId>,
}
