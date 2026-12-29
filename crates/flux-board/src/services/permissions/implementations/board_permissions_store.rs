use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::NetworkGrant;
use crate::api::BoardPermissionScope;
use crate::model::implementations::sha256::board_content_hash;
use crate::services::permissions::structs::board_permissions_store::BoardPermissionsStore;
use crate::services::permissions::structs::permissions_file::PermissionsFile;
use crate::services::permissions::structs::stored_grant::StoredGrant;

const FORMAT_VERSION: u64 = 1;
const MAX_GRANTS: usize = 512;

static STORE_LOCK: Mutex<()> = Mutex::new(());

impl BoardPermissionsStore {
    /// Resolves the store path with strict profile isolation for tests and offscreen scenarios.
    pub fn open_default() -> Self {
        let path = resolve_path(
            std::env::var_os("FLUX_BOARD_PERMISSIONS_FILE"),
            std::env::var_os("FLUX_AGENT_SESSIONS_FILE")
                .or_else(|| std::env::var_os("FLUX_CLAUDE_SESSIONS_FILE")),
            cfg!(test),
            cfg!(feature = "scenario"),
            flux_platform::paths::support_dir(),
        );
        Self { path }
    }

    /// Opens a store backed by an explicit file path (primarily for unit tests).
    pub fn at(path: PathBuf) -> Self {
        Self { path: Some(path) }
    }

    /// Loads persisted grants for `(scope, html)` and prunes stale grants if the HTML changed.
    pub fn load_for(&self, scope: &BoardPermissionScope, html: &str) -> Vec<NetworkGrant> {
        if !scope.is_allowed() {
            return Vec::new();
        }
        let Some(path) = self.path.as_deref() else {
            return Vec::new();
        };
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut file = read_file(path);
        let scope_key = scope.scope_key();
        let hash = board_content_hash(html);
        let before = file.grants.len();
        file.grants
            .retain(|entry| entry.scope_key != scope_key || entry.content_hash == hash);
        if file.grants.len() != before {
            let _ = write_file(path, &file);
        }
        file.grants
            .into_iter()
            .filter(|entry| entry.scope_key == scope_key && entry.content_hash == hash)
            .map(|entry| entry.grant)
            .collect()
    }

    /// Persists one fingerprinted grant bound to `(scope, html)` and drops stale HTML revisions.
    pub fn add(&self, scope: &BoardPermissionScope, html: &str, grant: NetworkGrant) {
        if !scope.is_allowed() {
            return;
        }
        let Some(path) = self.path.as_deref() else {
            return;
        };
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut file = read_file(path);
        let scope_key = scope.scope_key();
        let hash = board_content_hash(html);
        file.grants
            .retain(|entry| entry.scope_key != scope_key || entry.content_hash == hash);
        if file.grants.iter().any(|entry| {
            entry.scope_key == scope_key
                && entry.content_hash == hash
                && entry.grant.url_digest == grant.url_digest
        }) {
            return;
        }
        file.grants.push(StoredGrant {
            scope_key,
            session_key: scope.session_key(),
            content_hash: hash,
            grant,
        });
        if file.grants.len() > MAX_GRANTS {
            let excess = file.grants.len() - MAX_GRANTS;
            file.grants.drain(..excess);
        }
        let _ = write_file(path, &file);
    }

    /// Revokes one persisted grant by opaque ID within `scope`.
    pub fn revoke(&self, scope: &BoardPermissionScope, grant_id: &str) {
        let Some(path) = self.path.as_deref() else {
            return;
        };
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut file = read_file(path);
        let scope_key = scope.scope_key();
        let before = file.grants.len();
        file.grants
            .retain(|entry| !(entry.scope_key == scope_key && entry.grant.id == grant_id));
        if file.grants.len() != before {
            let _ = write_file(path, &file);
        }
    }

    /// Drops all persisted grants belonging to `scope` (board closed/replaced or saved copy deleted).
    pub fn forget_scope(&self, scope: &BoardPermissionScope) {
        let Some(path) = self.path.as_deref() else {
            return;
        };
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut file = read_file(path);
        let scope_key = scope.scope_key();
        let before = file.grants.len();
        file.grants.retain(|entry| entry.scope_key != scope_key);
        if file.grants.len() != before {
            let _ = write_file(path, &file);
        }
    }

    /// Drops all persisted board grants belonging to one deleted chat session.
    pub fn forget_chat_session(&self, project: &str, agent_id: &str, session_id: &str) {
        if project.is_empty() || agent_id.is_empty() || session_id.is_empty() {
            return;
        }
        let Some(path) = self.path.as_deref() else {
            return;
        };
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut file = read_file(path);
        let target = BoardPermissionScope::chat_session_key(project, agent_id, session_id);
        let before = file.grants.len();
        file.grants
            .retain(|entry| entry.session_key.as_deref() != Some(target.as_str()));
        if file.grants.len() != before {
            let _ = write_file(path, &file);
        }
    }
}

fn resolve_path(
    explicit: Option<OsString>,
    sessions_file: Option<OsString>,
    in_test: bool,
    scenario: bool,
    support_dir: Option<PathBuf>,
) -> Option<PathBuf> {
    if let Some(path) = explicit.filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(path));
    }
    if let Some(sessions) = sessions_file.filter(|f| !f.is_empty()) {
        return Some(PathBuf::from(sessions).with_file_name("board-permissions.json"));
    }
    if in_test || scenario {
        return None;
    }
    Some(support_dir?.join("board-permissions.json"))
}

fn read_file(path: &Path) -> PermissionsFile {
    let Ok(text) = fs::read_to_string(path) else {
        return PermissionsFile {
            version: FORMAT_VERSION,
            grants: Vec::new(),
        };
    };
    match serde_json::from_str::<PermissionsFile>(&text) {
        Ok(file) if file.version == FORMAT_VERSION => file,
        _ => PermissionsFile {
            version: FORMAT_VERSION,
            grants: Vec::new(),
        },
    }
}

fn write_file(path: &Path, file: &PermissionsFile) -> io::Result<()> {
    if file.grants.is_empty() {
        return match fs::remove_file(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        };
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let payload = serde_json::to_vec_pretty(&PermissionsFile {
        version: FORMAT_VERSION,
        grants: file.grants.clone(),
    })?;
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let temp = path.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    let result = (|| -> io::Result<()> {
        let mut handle = opts.open(&temp)?;
        handle.write_all(&payload)?;
        handle.sync_all()?;
        drop(handle);
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AccessDecision, BoardAccess, PREVIEW_ID};

    const FX_URL: &str = "https://api.freecurrencyapi.com/v1/latest?apikey=secret_dummy_token_999&base_currency=USD&currencies=EUR,RUB";

    fn chat_scope(project: &str, session: &str, board: &str) -> BoardPermissionScope {
        BoardPermissionScope::Chat {
            project: project.into(),
            agent_id: "claude".into(),
            session_id: session.into(),
            board_id: board.into(),
        }
    }

    fn test_dir(label: &str) -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "flux-board-perms-{label}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn persistent_always_grant_survives_restart_never_leaks_secrets_and_resets_on_html_change() {
        let dir = test_dir("restart");
        let file = dir.join("board-permissions.json");
        let store = BoardPermissionsStore::at(file.clone());
        let scope = chat_scope("/proj/a", "sess-1", "fx-desk");
        let html_v1 = "<h1>FX Desk v1</h1>";
        let html_v2 = "<h1>FX Desk v2</h1>";

        let mut gate = BoardAccess::for_document(scope.scope_key(), html_v1, vec![]);
        let token = gate.request(FX_URL).unwrap().0;
        let (approved, grant) = gate.authorize(token, AccessDecision::Always);
        assert_eq!(approved.unwrap().0, FX_URL);
        let grant = grant.unwrap();
        store.add(&scope, html_v1, grant.clone());

        // File on disk must NEVER contain the plaintext API key or raw query string.
        let disk = fs::read_to_string(&file).unwrap();
        assert!(!disk.contains("secret_dummy_token_999"));
        assert!(!disk.contains("USD"));
        assert!(!disk.contains("EUR,RUB"));
        assert!(disk.contains("api.freecurrencyapi.com"));
        assert!(disk.contains("apikey=…"));

        // After restart: same scope + same HTML loads the grant and permits exact URL only.
        let loaded = store.load_for(&scope, html_v1);
        assert_eq!(loaded.len(), 1);
        let reloaded = BoardAccess::for_document(scope.scope_key(), html_v1, loaded);
        assert!(reloaded.permits(FX_URL));
        assert!(!reloaded.permits(
            "https://api.freecurrencyapi.com/v1/latest?apikey=secret_dummy_token_999&base_currency=EUR"
        ));
        assert!(!reloaded.permits("https://api.freecurrencyapi.com/v1/status"));

        // Isolation: other chat, other project, other board tab, and saved board see nothing.
        assert!(
            store
                .load_for(&chat_scope("/proj/a", "sess-2", "fx-desk"), html_v1)
                .is_empty()
        );
        assert!(
            store
                .load_for(&chat_scope("/proj/b", "sess-1", "fx-desk"), html_v1)
                .is_empty()
        );
        assert!(
            store
                .load_for(&chat_scope("/proj/a", "sess-1", "other"), html_v1)
                .is_empty()
        );
        assert!(
            store
                .load_for(
                    &BoardPermissionScope::Saved {
                        saved_board_id: "uuid-1".into()
                    },
                    html_v1
                )
                .is_empty()
        );

        // Replacing HTML resets and prunes the persisted grant automatically.
        assert!(store.load_for(&scope, html_v2).is_empty());
        assert!(store.load_for(&scope, html_v1).is_empty());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn revoke_forget_session_and_reject_local_preview() {
        let dir = test_dir("revoke");
        let file = dir.join("board-permissions.json");
        let store = BoardPermissionsStore::at(file.clone());
        let html = "<p>FX</p>";

        // Local preview is never stored.
        let preview = chat_scope("/proj/a", "sess-1", PREVIEW_ID);
        assert!(!preview.is_allowed());
        let mut pg = BoardAccess::for_document(preview.scope_key(), html, vec![]);
        let t = pg.request(FX_URL).unwrap().0;
        let (_, grant) = pg.authorize(t, AccessDecision::Always);
        store.add(&preview, html, grant.unwrap());
        assert!(!file.exists());

        // Saved board grant can be revoked directly.
        let saved = BoardPermissionScope::Saved {
            saved_board_id: "saved-uuid".into(),
        };
        let mut sg = BoardAccess::for_document(saved.scope_key(), html, vec![]);
        let t = sg.request(FX_URL).unwrap().0;
        let (_, grant) = sg.authorize(t, AccessDecision::Always);
        let grant = grant.unwrap();
        store.add(&saved, html, grant.clone());
        assert_eq!(store.load_for(&saved, html).len(), 1);
        store.revoke(&saved, &grant.id);
        assert!(store.load_for(&saved, html).is_empty());
        assert!(!file.exists());

        // Deleting a chat session forgets all boards in that chat, leaving other chats intact.
        let s1 = chat_scope("/proj/a", "sess-1", "b1");
        let s2 = chat_scope("/proj/a", "sess-2", "b1");
        for scope in [&s1, &s2] {
            let mut g = BoardAccess::for_document(scope.scope_key(), html, vec![]);
            let t = g.request(FX_URL).unwrap().0;
            let (_, grant) = g.authorize(t, AccessDecision::Always);
            store.add(scope, html, grant.unwrap());
        }
        store.forget_chat_session("/proj/a", "claude", "sess-1");
        assert!(store.load_for(&s1, html).is_empty());
        assert_eq!(store.load_for(&s2, html).len(), 1);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn path_resolution_respects_isolation() {
        assert_eq!(
            resolve_path(Some("/tmp/p.json".into()), None, true, true, None),
            Some(PathBuf::from("/tmp/p.json"))
        );
        assert_eq!(
            resolve_path(
                None,
                Some("/tmp/profile/agent-sessions.json".into()),
                true,
                true,
                None,
            ),
            Some(PathBuf::from("/tmp/profile/board-permissions.json"))
        );
        assert_eq!(
            resolve_path(None, None, true, false, Some(PathBuf::from("/sup"))),
            None
        );
        assert_eq!(
            resolve_path(None, None, false, true, Some(PathBuf::from("/sup"))),
            None
        );
        assert_eq!(
            resolve_path(None, None, false, false, Some(PathBuf::from("/sup"))),
            Some(PathBuf::from("/sup/board-permissions.json"))
        );
    }
}
