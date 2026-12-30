//! Looking for what can be run: at once in a document that has just opened, a moment after the last
//! letter in one being edited.

use std::path::{Path, PathBuf};
use std::time::Duration;

use flux_run::{FileTargets, RunTarget};
use gpui::{App, Context, Entity, EntityId, Task};

use crate::editor::Editor;
use crate::run::ui::marks::RunMarks;

/// The text is looked through once the typing pauses for this long: until then the marks follow the
/// edits.
pub(in crate::run::ui::marks) const PAUSE: Duration = Duration::from_millis(300);

impl RunMarks {
    /// Looks through every open document again: the project is another one, or its manifests, which
    /// say what runs the code, have changed.
    pub(crate) fn look_again(&mut self, cx: &mut Context<Self>) {
        let files: Vec<EntityId> = self.files.keys().copied().collect();
        for id in files {
            self.look(id, Duration::ZERO, cx);
        }
    }

    /// Looks through the document after `pause`; one that is still being looked through is left.
    pub(in crate::run::ui::marks) fn look(
        &mut self,
        id: EntityId,
        pause: Duration,
        cx: &mut Context<Self>,
    ) {
        let Some(file) = self.files.get_mut(&id) else {
            return;
        };
        let Some(editor) = file.editor.upgrade() else {
            return;
        };
        file.path = document_path(&editor, cx);
        let place = place(self.root.as_deref(), file.path.as_deref());
        let Some((root, path)) = place else {
            (file.targets, file.looking) = (FileTargets::default(), None);
            return editor.update(cx, |editor, cx| editor.set_gutter_marks(None, cx));
        };
        // The text has the place for its marks from the first frame on.
        if editor.read(cx).gutter_marks().is_none() {
            editor.update(cx, |editor, cx| {
                editor.set_gutter_marks(Some(Vec::new()), cx)
            });
        }
        let editor = editor.downgrade();
        file.looking = Some(cx.spawn(async move |this, cx| {
            if !pause.is_zero() {
                cx.background_executor().timer(pause).await;
            }
            let Ok(text) = editor.read_with(cx, |editor, _| editor.document().text().clone())
            else {
                return;
            };
            let targets = cx
                .background_executor()
                .spawn(async move { flux_run::detect_targets(&root, &path, &text.to_string()) })
                .await;
            this.update(cx, |this, cx| this.found(id, targets, cx)).ok();
        }));
    }

    /// What the caret of `editor` stands in; outside of everything, all the tests of the file. The
    /// text is looked through as it is now, whatever its marks know.
    pub(crate) fn at_caret(&self, editor: &Entity<Editor>, cx: &App) -> Task<Option<RunTarget>> {
        let path = document_path(editor, cx);
        let Some((root, path)) = place(self.root.as_deref(), path.as_deref()) else {
            return Task::ready(None);
        };
        let document = editor.read(cx).document();
        let text = document.text().clone();
        let line = text.char_to_line(document.selection().primary().head);
        cx.background_executor().spawn(async move {
            let targets = flux_run::detect_targets(&root, &path, &text.to_string());
            targets.at(line).cloned()
        })
    }
}

fn document_path(editor: &Entity<Editor>, cx: &App) -> Option<PathBuf> {
    editor.read(cx).document().path().map(Path::to_path_buf)
}

/// The project and the file in it, if there may be something to run there.
fn place(root: Option<&Path>, path: Option<&Path>) -> Option<(PathBuf, PathBuf)> {
    let (root, path) = root.zip(path)?;
    (path.starts_with(root) && flux_run::may_have_targets(path))
        .then(|| (root.to_path_buf(), path.to_path_buf()))
}
