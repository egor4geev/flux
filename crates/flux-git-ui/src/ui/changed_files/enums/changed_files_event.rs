use crate::ui::changed_files::ListedFile;

pub(crate) enum ChangedFilesEvent {
    /// Another file is chosen (by the user, or the first one of new files); `None` — a folder, or no files.
    Chosen,
    /// ↵ or a double click on a file.
    Open(ListedFile),
}
