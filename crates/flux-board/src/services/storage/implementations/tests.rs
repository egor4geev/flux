use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;

use serde_json::json;

use super::manifest::{CURRENT, revision};
use crate::services::storage::Manifest;
use crate::{
    BoardSnapshotLoader, BoardSource, BoardStore, Document, SavedBoardSummary, SnapshotRequest,
    StoredBoard,
};

const ID: &str = "ece8b994-e904-4a2d-b73c-ec585beee53c";
const OTHER: &str = "b3f6d5aa-fed2-4284-ad26-7bc59b6c1aab";

fn with_store(test: impl FnOnce(BoardStore)) {
    let path = std::env::temp_dir().join(format!("flux-gallery-{:016x}", revision()));
    fs::create_dir(&path).unwrap();
    test(BoardStore::new(path.join("gallery")));
    fs::remove_dir_all(path).unwrap();
}

fn board(id: &str, title: &str) -> StoredBoard {
    let project = std::env::temp_dir().join("Missing test project");
    StoredBoard {
        summary: SavedBoardSummary::new(
            id,
            title,
            Some(project.clone()),
            "Project",
            10,
            Some(9),
            "stale",
            Some("stale".into()),
        )
        .with_agent("claude", "Claude")
        .with_chat_title("Report"),
        source: BoardSource {
            project,
            agent_id: "claude".into(),
            session_id: Some("session-123".into()),
            board_id: "page 1".into(),
        },
        document: Document::new(
            format!("<p>{title}</p><script>hidden</script>"),
            json!({"title":title,"sales":[1,2,"Москва"]}),
        )
        .unwrap(),
    }
}

fn png(width: u32) -> Arc<[u8]> {
    let image = image::DynamicImage::new_rgba8(width, 10);
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    bytes.into_inner().into()
}

fn request(summary: &SavedBoardSummary) -> SnapshotRequest {
    SnapshotRequest {
        board_id: summary.id.clone(),
        snapshot_key: summary.snapshot_key.clone().unwrap(),
        dark_theme: true,
    }
}

fn payload(store: &BoardStore, ext: &str) -> PathBuf {
    let dir = store.root.join(ID);
    let rev = Manifest::read(&dir, ID).unwrap().revision;
    dir.join(format!("{rev:016x}.{ext}"))
}

#[test]
fn reopens_an_independent_copy_with_search_and_lazy_snapshot() {
    with_store(|store| {
        assert!(store.list().unwrap().is_empty());
        let original = board(ID, "Выручка");
        let bytes = png(31);
        let saved = store.save(original.clone(), Some(bytes.clone())).unwrap();
        assert_eq!(saved.aspect_size, Some((31, 10)));
        assert!(saved.search_text.contains("Выручка"));
        assert!(saved.search_text.contains("Москва"));
        assert!(!saved.search_text.contains("hidden"));
        assert!(!saved.search_text.contains("stale"));
        let reopened = BoardStore::new(store.root);
        assert_eq!(reopened.list().unwrap(), std::slice::from_ref(&saved));
        let loaded = reopened.load_board(ID).unwrap();
        assert_eq!(loaded.document, original.document);
        assert_eq!(loaded.source, original.source);
        assert_eq!(loaded.summary, saved);
        let snapshot = reopened.load(&request(&saved)).unwrap();
        assert_eq!(snapshot.bytes, bytes);
        assert_eq!(snapshot.media_type, "image/png");
    });
}

#[test]
fn replaces_the_whole_revision_and_rejects_stale_requests() {
    with_store(|store| {
        let old = store.save(board(ID, "old"), Some(png(12))).unwrap();
        let old_html = payload(&store, "html");
        let old_image = payload(&store, "png");
        store.mark_opened(ID, 60).unwrap();
        let new = store.save(board(ID, "new"), Some(png(35))).unwrap();
        assert_ne!(old.snapshot_key, new.snapshot_key);
        assert_eq!(new.opened_at_unix, Some(60));
        assert_eq!(store.list().unwrap(), std::slice::from_ref(&new));
        assert!(!old_html.exists() && !old_image.exists());
        assert!(store.load(&request(&old)).is_none());
        assert_eq!(store.load(&request(&new)).unwrap().bytes, png(35));
        assert_eq!(
            store.load_board(ID).unwrap().document,
            board(ID, "new").document
        );
        let last = store.save(board(ID, "last"), None).unwrap();
        assert_eq!(last.snapshot_key, None);
        assert!(store.load(&request(&new)).is_none());
        assert_eq!(fs::read_dir(store.root.join(ID)).unwrap().count(), 3);
    });
}

#[test]
fn changing_scope_keeps_the_original_project_without_a_live_session() {
    with_store(|store| {
        let mut original = board(ID, "private");
        original.source.session_id = None;
        let source = original.source.clone();
        let saved = store.save(original, Some(png(7))).unwrap();
        store.set_shared(ID, true).unwrap();
        store.rename(ID, "  Shared  ").unwrap();
        store.mark_opened(ID, 20).unwrap();
        store.mark_opened(ID, 15).unwrap();
        let reopened = BoardStore::new(store.root);
        let shared = reopened.load_board(ID).unwrap();
        assert!(shared.summary.is_shared());
        assert_eq!(shared.summary.title, "Shared");
        assert_eq!(shared.summary.opened_at_unix, Some(20));
        assert_eq!(shared.summary.snapshot_key, saved.snapshot_key);
        assert_eq!(
            reopened.list_with_sources().unwrap(),
            [(shared.summary, source.clone())]
        );
        reopened.set_shared(ID, false).unwrap();
        let private = reopened.load_board(ID).unwrap();
        assert_eq!(private.source, source);
        assert_eq!(private.summary.project_path, Some(source.project));
        assert_eq!(private.summary.saved_at_unix, 10);
    });
}

#[test]
fn an_interrupted_or_failed_replacement_preserves_the_last_commit() {
    with_store(|store| {
        let old = store.save(board(ID, "old"), Some(png(3))).unwrap();
        let dir = store.root.join(ID);
        let temp = dir.join("1234567890123456.tmp");
        let orphan = dir.join("1234567890123456.html");
        fs::write(&temp, "partial manifest").unwrap();
        fs::write(&orphan, "partial revision").unwrap();
        assert!(
            store
                .save(board(ID, "bad"), Some(vec![1, 2, 3].into()))
                .is_err()
        );
        assert!(store.rename(ID, "  ").is_err());
        assert!(store.rename(ID, &"ю".repeat(257)).is_err());
        assert_eq!(store.load_board(ID).unwrap().summary, old);
        assert!(store.load(&request(&old)).is_some());
        store.save(board(ID, "new"), None).unwrap();
        assert!(!temp.exists() && !orphan.exists());
    });
}

#[test]
fn damaged_payload_is_isolated_and_list_does_not_read_it() {
    with_store(|store| {
        let saved = store.save(board(ID, "first"), Some(png(12))).unwrap();
        let good = store.save(board(OTHER, "second"), None).unwrap();
        let html = payload(&store, "html");
        let length = fs::metadata(&html).unwrap().len();
        // Same byte count, but an invalid document: load must call Document::new again.
        fs::write(&html, " ".repeat(length as usize)).unwrap();
        fs::write(payload(&store, "png"), b"broken").unwrap();
        assert_eq!(store.list().unwrap().len(), 2);
        assert!(store.load_board(ID).is_err());
        assert!(store.load(&request(&saved)).is_none());
        assert_eq!(store.load_board(OTHER).unwrap().summary, good);
        fs::write(store.root.join(ID).join(CURRENT), "{").unwrap();
        assert_eq!(store.list().unwrap(), std::slice::from_ref(&good));
        store.delete(ID).unwrap();
        assert!(!store.root.join(ID).exists());
        assert!(store.load_board(ID).is_err());
        assert_eq!(BoardStore::new(store.root).list().unwrap(), [good]);
    });
}

#[test]
fn refuses_aliases_forged_manifests_and_oversized_files() {
    with_store(|store| {
        for id in [
            "",
            "..",
            "../trash",
            "sub/file",
            "C:\\bad",
            &ID.to_uppercase(),
        ] {
            assert!(store.save(board(id, "bad"), None).is_err());
            assert!(store.load_board(id).is_err());
            assert!(store.delete(id).is_err());
        }
        let mut entry = board(ID, "bad");
        entry.source.project = PathBuf::from("../project");
        entry.summary.project_path = None;
        assert!(store.save(entry, None).is_err());
        store.save(board(ID, "ok"), Some(png(20))).unwrap();
        let dir = store.root.join(ID);
        let path = dir.join(CURRENT);
        let manifest = fs::read(&path).unwrap();
        for (field, value) in [
            ("id", json!(OTHER)),
            ("snapshot_key", json!("../../other")),
            ("saved_at_unix", json!(i64::MAX)),
            ("project_path", json!("/a/different/project")),
        ] {
            let mut record: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
            record["summary"][field] = value;
            fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
            assert!(store.load_board(ID).is_err());
            assert!(store.list().unwrap().is_empty());
        }
        fs::write(&path, manifest).unwrap();
        fs::write(payload(&store, "data"), vec![b' '; 262145]).unwrap();
        assert!(store.load_board(ID).is_err());
        fs::write(path, vec![b' '; 131073]).unwrap();
        assert!(store.list().unwrap().is_empty());
    });
}

#[cfg(unix)]
#[test]
fn rejects_symlinked_directories_and_files_without_touching_targets() {
    use std::os::unix::fs::symlink;
    with_store(|store| {
        let good = store.save(board(ID, "first"), None).unwrap();
        symlink(store.root.join(ID), store.root.join(OTHER)).unwrap();
        assert!(store.delete(OTHER).is_err());
        assert!(store.save(board(OTHER, "bad"), None).is_err());
        assert_eq!(store.list().unwrap(), [good]);
        let html = payload(&store, "html");
        let target = store.root.join("outside");
        fs::rename(&html, &target).unwrap();
        fs::hard_link(&target, &html).unwrap();
        assert!(store.load_board(ID).is_err());
        fs::remove_file(&html).unwrap();
        symlink(&target, &html).unwrap();
        assert!(store.load_board(ID).is_err());
        store.delete(ID).unwrap();
        assert!(target.exists());
    });
}

#[test]
fn separate_handles_serialize_metadata_changes_and_document_replacements() {
    with_store(|store| {
        store.save(board(ID, "initial"), None).unwrap();
        thread::scope(|scope| {
            let other = BoardStore::new(store.root.clone());
            scope.spawn(move || other.set_shared(ID, true).unwrap());
            scope.spawn(|| store.rename(ID, "renamed").unwrap());
            scope.spawn(|| store.mark_opened(ID, 32).unwrap());
        });
        let saved = store.load_board(ID).unwrap();
        assert!(saved.summary.is_shared());
        assert_eq!(saved.summary.title, "renamed");
        assert_eq!(saved.summary.opened_at_unix, Some(32));

        store.save(board(ID, "start"), None).unwrap();
        thread::scope(|scope| {
            for n in 0..3 {
                let other = BoardStore::new(store.root.clone());
                scope.spawn(move || {
                    for i in 0..5 {
                        other
                            .save(board(ID, &format!("board {n} version {i}")), None)
                            .unwrap();
                        let loaded = other.load_board(ID).unwrap();
                        assert_eq!(loaded.document, board(ID, &loaded.summary.title).document);
                    }
                });
            }
        });
        assert_eq!(store.list().unwrap().len(), 1);
    });
}

#[test]
fn indexes_two_hundred_boards_without_documents_or_snapshots() {
    with_store(|store| {
        for i in 0..200 {
            let id = format!("00000000-0000-4000-8000-{i:012x}");
            let entry = board(&id, &format!("Dashboard {i}"));
            store.save(entry, Some(png(12))).unwrap();
            let dir = store.root.join(&id);
            let revision = Manifest::read(&dir, &id).unwrap().revision;
            for ext in ["html", "data", "png"] {
                fs::remove_file(dir.join(format!("{revision:016x}.{ext}"))).unwrap();
            }
        }
        let reopened = BoardStore::new(store.root);
        let rows = reopened.list_with_sources().unwrap();
        assert_eq!(rows.len(), 200);
        assert_eq!(rows[199].0.title, "Dashboard 199");
        assert_eq!(rows[199].1.board_id, "page 1");
        assert!(rows[199].0.search_text.contains("Москва"));
        assert!(reopened.load_board(&rows[199].0.id).is_err());
    });
}

#[test]
fn failed_commit_removes_only_staged_files() {
    with_store(|store| {
        let dir = store.root.join(ID);
        // Force the final rename to fail after all three payloads have been staged.
        fs::create_dir_all(dir.join(CURRENT)).unwrap();
        assert!(store.save(board(ID, "blocked"), Some(png(14))).is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        assert!(dir.join(CURRENT).is_dir());
        assert!(store.list().unwrap().is_empty());
    });
}

#[test]
fn delete_invalidates_documents_snapshots_and_late_edits() {
    with_store(|store| {
        let saved = store.save(board(ID, "remove"), Some(png(14))).unwrap();
        let other = store.clone();
        store.delete(ID).unwrap();
        assert!(other.load(&request(&saved)).is_none());
        assert!(other.rename(ID, "late").is_err());
        assert!(other.mark_opened(ID, 30).is_err());
        let reopened = BoardStore::new(store.root);
        assert!(reopened.list_with_sources().unwrap().is_empty());
        assert!(reopened.load_board(ID).is_err());
        assert!(!reopened.root.join(ID).exists());
    });
}

#[test]
fn pending_preview_preserves_edits_and_cannot_replace_a_newer_board() {
    with_store(|store| {
        store
            .save_with_pending_preview(board(ID, "first"), || {
                assert_eq!(store.load_board(ID).unwrap().summary.title, "first");
                store.rename(ID, "edited").unwrap();
                Some(png(12))
            })
            .unwrap();
        let saved = store.load_board(ID).unwrap().summary;
        assert_eq!(saved.title, "edited");
        assert!(saved.snapshot_key.is_some());
        store
            .save_with_pending_preview(board(ID, "second"), || {
                store.save(board(ID, "third"), None).unwrap();
                Some(png(20))
            })
            .unwrap();
        let latest = store.load_board(ID).unwrap().summary;
        assert_eq!(latest.title, "third");
        assert!(latest.snapshot_key.is_none());
        store
            .save_with_pending_preview(board(ID, "last"), || {
                store.delete(ID).unwrap();
                Some(png(25))
            })
            .unwrap();
        assert!(store.list().unwrap().is_empty());
    });
}
