use crate::search::ui::project_search::Heading;

/// A row of the results list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::search::ui::project_search) enum Row {
    /// A group's heading, when there are files found by name: «Files» over them, «Text» over the
    /// text found.
    Heading(Heading),
    /// A file found by its name (index into `NamedFiles::hits`).
    NamedFile(usize),
    /// «N more files»: shows the rest of the files found by name.
    MoreFiles,
    /// Under «Text» while no text has been found: «Searching…», «No text matches».
    TextNote,
    /// A file header (index into `results`).
    File(usize),
    /// A line with matches: the file and the line within it.
    Line { file: usize, line: usize },
}
