//! The picture popup (`media/image_popup.rs`): Claude's pictures from the chat and the message box,
//! opened over the window.

pub(super) const STRINGS: &[(&str, &str)] = &[
    // The head of the window.
    ("Viewer", "Просмотр"),
    ("Open in Tab", "Открыть во вкладке"),
    ("Previous Picture", "Предыдущая картинка"),
    ("Next Picture", "Следующая картинка"),
    // The command palette (action names).
    ("Image Popup", "Просмотр картинки"),
];
