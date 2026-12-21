use std::path::PathBuf;

/// A plugin's files: a folder on disk, or the embedded files of a bundled plugin.
#[derive(Debug, Clone)]
pub enum PluginFiles {
    Disk(PathBuf),
    Embedded(&'static [(&'static str, &'static [u8])]),
}
