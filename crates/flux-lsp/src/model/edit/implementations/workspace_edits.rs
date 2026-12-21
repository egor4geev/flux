use std::path::PathBuf;

use lsp_types::{
    DocumentChangeOperation, DocumentChanges, OneOf, ResourceOp, TextDocumentEdit, WorkspaceEdit,
};

use crate::model::edit::FileChange;
use crate::position::path_from_uri;

/// File edits of a workspace edit (`documentChanges` if present, else `changes`), in a stable
/// order: `documentChanges` in their order, `changes` sorted by path. With `documentChanges`, a
/// file may appear more than once; each entry then refers to the text after the previous ones, so
/// apply them in order. Resource operations (create, rename, delete files) and non-`file` URIs are
/// not supported: `Err` with a message.
pub fn workspace_files(
    edit: &WorkspaceEdit,
) -> Result<Vec<(PathBuf, Vec<lsp_types::TextEdit>)>, String> {
    let mut files = Vec::new();
    if let Some(changes) = &edit.document_changes {
        let document_edits: Vec<&TextDocumentEdit> = match changes {
            DocumentChanges::Edits(edits) => edits.iter().collect(),
            DocumentChanges::Operations(operations) => {
                let mut edits = Vec::new();
                for operation in operations {
                    match operation {
                        DocumentChangeOperation::Edit(edit) => edits.push(edit),
                        DocumentChangeOperation::Op(_) => {
                            return Err(
                                "creating, renaming, or deleting files is not supported".into()
                            );
                        }
                    }
                }
                edits
            }
        };
        for document in document_edits {
            let path = file_path(&document.text_document.uri)?;
            let edits = document
                .edits
                .iter()
                .map(|edit| match edit {
                    OneOf::Left(edit) => edit.clone(),
                    OneOf::Right(annotated) => annotated.text_edit.clone(),
                })
                .collect();
            files.push((path, edits));
        }
    } else if let Some(changes) = &edit.changes {
        for (uri, edits) in changes {
            files.push((file_path(uri)?, edits.clone()));
        }
        files.sort_by(|(a, _), (b, _)| a.cmp(b));
    }
    Ok(files)
}

/// The steps of a workspace edit in order: `documentChanges` (edits and file operations) as the
/// server sent them, else `changes` sorted by path. Non-`file` URIs: `Err` with a message.
pub fn workspace_changes(edit: &WorkspaceEdit) -> Result<Vec<FileChange>, String> {
    let Some(DocumentChanges::Operations(operations)) = &edit.document_changes else {
        return Ok(workspace_files(edit)?
            .into_iter()
            .map(|(path, edits)| FileChange::Edit { path, edits })
            .collect());
    };
    let mut changes = Vec::new();
    for operation in operations {
        changes.push(match operation {
            DocumentChangeOperation::Edit(document) => FileChange::Edit {
                path: file_path(&document.text_document.uri)?,
                edits: text_edits(document),
            },
            DocumentChangeOperation::Op(ResourceOp::Create(create)) => {
                let options = create.options.as_ref();
                FileChange::Create {
                    path: file_path(&create.uri)?,
                    overwrite: options.and_then(|o| o.overwrite).unwrap_or(false),
                    ignore_if_exists: options.and_then(|o| o.ignore_if_exists).unwrap_or(false),
                }
            }
            DocumentChangeOperation::Op(ResourceOp::Rename(rename)) => {
                let options = rename.options.as_ref();
                FileChange::Rename {
                    from: file_path(&rename.old_uri)?,
                    to: file_path(&rename.new_uri)?,
                    overwrite: options.and_then(|o| o.overwrite).unwrap_or(false),
                    ignore_if_exists: options.and_then(|o| o.ignore_if_exists).unwrap_or(false),
                }
            }
            DocumentChangeOperation::Op(ResourceOp::Delete(delete)) => {
                let options = delete.options.as_ref();
                FileChange::Delete {
                    path: file_path(&delete.uri)?,
                    recursive: options.and_then(|o| o.recursive).unwrap_or(false),
                    ignore_if_not_exists: options
                        .and_then(|o| o.ignore_if_not_exists)
                        .unwrap_or(false),
                }
            }
        });
    }
    Ok(changes)
}

fn text_edits(document: &TextDocumentEdit) -> Vec<lsp_types::TextEdit> {
    document
        .edits
        .iter()
        .map(|edit| match edit {
            OneOf::Left(edit) => edit.clone(),
            OneOf::Right(annotated) => annotated.text_edit.clone(),
        })
        .collect()
}

fn file_path(uri: &lsp_types::Uri) -> Result<PathBuf, String> {
    path_from_uri(uri).ok_or_else(|| format!("not a local file: {}", uri.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::edit::edit;
    use lsp_types::{
        AnnotatedTextEdit, CreateFile, OptionalVersionedTextDocumentIdentifier, ResourceOp, Uri,
    };
    use std::collections::HashMap;
    use std::str::FromStr;

    fn uri(s: &str) -> Uri {
        Uri::from_str(s).unwrap()
    }

    /// The path `file://` + `path` names: on Windows `/a.rs` is a file of the current drive.
    fn local(path: &str) -> PathBuf {
        std::path::absolute(path).unwrap()
    }

    #[test]
    // `Uri` caches its parse in a `Cell`; `WorkspaceEdit` keys its map by it all the same.
    #[allow(clippy::mutable_key_type)]
    fn changes_are_sorted_by_path() {
        let mut changes = HashMap::new();
        changes.insert(uri("file:///b.rs"), vec![edit((0, 0), (0, 0), "b")]);
        changes.insert(uri("file:///a%20x.rs"), vec![edit((0, 0), (0, 0), "a")]);
        let files = workspace_files(&WorkspaceEdit::new(changes)).unwrap();
        let paths: Vec<_> = files.iter().map(|(p, _)| p.clone()).collect();
        assert_eq!(paths, [local("/a x.rs"), local("/b.rs")]);
    }

    #[test]
    fn document_changes_keep_their_order_and_annotated_edits() {
        let document = |path: &str, edits| TextDocumentEdit {
            text_document: OptionalVersionedTextDocumentIdentifier {
                uri: uri(path),
                version: Some(1),
            },
            edits,
        };
        let edit = WorkspaceEdit {
            document_changes: Some(DocumentChanges::Edits(vec![
                document("file:///z.rs", vec![OneOf::Left(edit((0, 0), (0, 0), "z"))]),
                document(
                    "file:///a.rs",
                    vec![OneOf::Right(AnnotatedTextEdit {
                        text_edit: edit((0, 0), (0, 1), "a"),
                        annotation_id: "rename".into(),
                    })],
                ),
            ])),
            // Ignored when `documentChanges` are present.
            changes: Some(HashMap::from([(
                uri("file:///ignored.rs"),
                vec![edit((0, 0), (0, 0), "x")],
            )])),
            ..Default::default()
        };
        let files = workspace_files(&edit).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].0, local("/z.rs"));
        assert_eq!(
            files[1],
            (local("/a.rs"), vec![self::edit((0, 0), (0, 1), "a")])
        );
    }

    #[test]
    fn resource_operations_and_remote_files_are_errors() {
        let create = WorkspaceEdit {
            document_changes: Some(DocumentChanges::Operations(vec![
                DocumentChangeOperation::Op(ResourceOp::Create(CreateFile {
                    uri: uri("file:///new.rs"),
                    options: None,
                    annotation_id: None,
                })),
            ])),
            ..Default::default()
        };
        assert!(workspace_files(&create).is_err());
        let remote = WorkspaceEdit::new(HashMap::from([(
            uri("https://example.com/a.rs"),
            vec![edit((0, 0), (0, 0), "x")],
        )]));
        assert!(workspace_files(&remote).is_err());
        assert!(workspace_changes(&remote).is_err());
    }

    #[test]
    fn file_operations_keep_their_order_with_the_edits() {
        let edit = WorkspaceEdit {
            document_changes: Some(DocumentChanges::Operations(vec![
                DocumentChangeOperation::Op(ResourceOp::Create(CreateFile {
                    uri: uri("file:///src/new.rs"),
                    options: Some(lsp_types::CreateFileOptions {
                        overwrite: None,
                        ignore_if_exists: Some(true),
                    }),
                    annotation_id: None,
                })),
                DocumentChangeOperation::Edit(TextDocumentEdit {
                    text_document: OptionalVersionedTextDocumentIdentifier {
                        uri: uri("file:///src/new.rs"),
                        version: None,
                    },
                    edits: vec![OneOf::Left(self::edit((0, 0), (0, 0), "fn moved() {}\n"))],
                }),
                DocumentChangeOperation::Op(ResourceOp::Delete(lsp_types::DeleteFile {
                    uri: uri("file:///src/old.rs"),
                    options: None,
                })),
            ])),
            ..Default::default()
        };
        assert_eq!(
            workspace_changes(&edit).unwrap(),
            vec![
                FileChange::Create {
                    path: local("/src/new.rs"),
                    overwrite: false,
                    ignore_if_exists: true,
                },
                FileChange::Edit {
                    path: local("/src/new.rs"),
                    edits: vec![self::edit((0, 0), (0, 0), "fn moved() {}\n")],
                },
                FileChange::Delete {
                    path: local("/src/old.rs"),
                    recursive: false,
                    ignore_if_not_exists: false,
                },
            ]
        );
        // Without file operations, the plain edits.
        let plain = WorkspaceEdit::new(HashMap::from([(
            uri("file:///b.rs"),
            vec![self::edit((0, 0), (0, 0), "x")],
        )]));
        assert_eq!(
            workspace_changes(&plain).unwrap(),
            vec![FileChange::Edit {
                path: local("/b.rs"),
                edits: vec![self::edit((0, 0), (0, 0), "x")],
            }]
        );
    }
}
