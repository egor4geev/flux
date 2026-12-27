/// Actions emitted by [`BoardGallery`](crate::gallery::BoardGallery) for the host to handle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GalleryEvent {
    /// Open the board in standalone full-screen mode.
    OpenFullScreen { id: String },
    /// Attach or open the board in the currently active chat.
    OpenInCurrentChat { id: String },
    /// Start a new chat with this board.
    OpenInNewChat { id: String },
    /// Navigate to the source chat where the board was created.
    OpenSourceChat { id: String },
    /// Ask an agent to refresh the board's data.
    RefreshData { id: String },
    /// Persist a new title for the board.
    Rename { id: String, title: String },
    /// Change visibility between project-scoped (`shared = false`) and all projects (`shared = true`).
    SetScope { id: String, shared: bool },
    /// User initiated deletion; gallery hid the board and started the undo window.
    /// Host must defer erasing files from disk until [`GalleryEvent::CommitDelete`].
    ScheduleDelete { id: String },
    /// User clicked Undo before the undo window elapsed; host must cancel the pending deletion.
    CancelDelete { id: String },
    /// The undo window expired (or was flushed); host may permanently delete the board from storage.
    CommitDelete { id: String },
    /// Record that the user viewed the board so storage can update its last-opened timestamp.
    MarkOpened { id: String },
    /// Close the gallery view and return focus to the previous workspace view.
    Close,
}
