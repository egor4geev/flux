/// Why a preset gives no list of files. The presets are Flux's own and the tests build each one:
/// this is the last line before the disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PlanError {
    /// The path isn't a relative one inside the project.
    Path(String),
    /// Two files with one path, for a file system that doesn't tell the case.
    Repeated(String),
    /// A replacement of the preset found nothing in its file.
    Replacement(String),
}
