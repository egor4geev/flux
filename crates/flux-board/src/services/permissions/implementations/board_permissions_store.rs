use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::api::BoardPermissionScope;
use crate::services::permissions::structs::board_permissions_store::BoardPermissionsStore;
use crate::services::permissions::structs::permissions_file::PermissionsFile;
use crate::services::permissions::structs::stored_grant::StoredGrant;

/// Version 1 held consents to exact addresses. They are not read as consents to whole sites, and
/// the file goes: nothing would delete the addresses in it with their chats any more.
const FORMAT_VERSION: u64 = 2;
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

    /// The sites always allowed for `scope`.
    pub fn load_for(&self, scope: &BoardPermissionScope) -> Vec<String> {
        if !scope.is_allowed() {
            return Vec::new();
        }
        let Some(path) = self.path.as_deref() else {
            return Vec::new();
        };
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let scope_key = scope.scope_key();
        read_file(path)
            .grants
            .into_iter()
            .filter(|entry| entry.scope_key == scope_key)
            .map(|entry| entry.site)
            .collect()
    }

    /// Remembers one site for `scope`.
    pub fn add(&self, scope: &BoardPermissionScope, site: &str) {
        if !scope.is_allowed() {
            return;
        }
        let Some(path) = self.path.as_deref() else {
            return;
        };
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut file = read_file(path);
        let scope_key = scope.scope_key();
        if file
            .grants
            .iter()
            .any(|entry| entry.scope_key == scope_key && entry.site == site)
        {
            return;
        }
        file.grants.push(StoredGrant {
            scope_key,
            session_key: scope.session_key(),
            site: site.to_owned(),
        });
        if file.grants.len() > MAX_GRANTS {
            let excess = file.grants.len() - MAX_GRANTS;
            file.grants.drain(..excess);
        }
        let _ = write_file(path, &file);
    }

    /// Forgets one site within `scope`.
    pub fn revoke(&self, scope: &BoardPermissionScope, site: &str) {
        let scope_key = scope.scope_key();
        self.remove(|entry| entry.scope_key == scope_key && entry.site == site);
    }

    /// Forgets one site everywhere: in the common list and in the boards' own.
    pub fn revoke_everywhere(&self, site: &str) {
        self.remove(|entry| entry.site == site);
    }

    /// Forgets all sites of `scope` (the board was closed or its saved copy deleted).
    pub fn forget_scope(&self, scope: &BoardPermissionScope) {
        let scope_key = scope.scope_key();
        self.remove(|entry| entry.scope_key == scope_key);
    }

    /// Forgets all sites of the boards in one deleted chat session.
    pub fn forget_chat_session(&self, project: &str, agent_id: &str, session_id: &str) {
        if project.is_empty() || agent_id.is_empty() || session_id.is_empty() {
            return;
        }
        let target = BoardPermissionScope::chat_session_key(project, agent_id, session_id);
        self.remove(|entry| entry.session_key.as_deref() == Some(target.as_str()));
    }

    fn remove(&self, matches: impl Fn(&StoredGrant) -> bool) {
        let Some(path) = self.path.as_deref() else {
            return;
        };
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut file = read_file(path);
        let before = file.grants.len();
        file.grants.retain(|entry| !matches(entry));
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
        _ => {
            if version(&text).is_some_and(|version| version < FORMAT_VERSION) {
                let _ = fs::remove_file(path);
            }
            PermissionsFile {
                version: FORMAT_VERSION,
                grants: Vec::new(),
            }
        }
    }
}

fn version(text: &str) -> Option<u64> {
    let file: serde_json::Value = serde_json::from_str(text).ok()?;
    file.get("version")?.as_u64()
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
    use crate::{AccessDecision, BoardAccess, PREVIEW_ID, RequestQueue, RequestStep};
    use std::time::Instant;

    const FX_URL: &str = "https://api.freecurrencyapi.com/v1/latest?apikey=secret_dummy_token_999&base_currency=USD&currencies=EUR,RUB";
    const FX_SITE: &str = "api.freecurrencyapi.com";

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

    fn saved_scope(id: &str) -> BoardPermissionScope {
        BoardPermissionScope::Saved {
            saved_board_id: id.into(),
        }
    }

    /// The user's «Always» for `FX_URL`: the only way a site gets into the list.
    fn allow_always(access: &mut BoardAccess) -> String {
        let mut queue = RequestQueue::default();
        queue.push(1, FX_URL).unwrap();
        assert!(matches!(
            queue.advance(access, Instant::now()),
            Some(RequestStep::Ask)
        ));
        let token = queue.question().unwrap().0;
        let answer = queue.answer(token, AccessDecision::Always, access).unwrap();
        answer.new_site.unwrap()
    }

    #[test]
    fn an_allowed_site_survives_a_restart_and_belongs_to_one_board() {
        let dir = test_dir("restart");
        let file = dir.join("board-permissions.json");
        let store = BoardPermissionsStore::at(file.clone());
        let scope = chat_scope("/proj/a", "sess-1", "fx-desk");
        let site = allow_always(&mut BoardAccess::default());
        store.add(&scope, &site);
        store.add(&scope, &site);

        // The file names the site, never the address, its parameters or keys.
        let disk = fs::read_to_string(&file).unwrap();
        assert!(disk.contains("\"version\": 2") && disk.contains(FX_SITE));
        for secret in ["secret_dummy", "apikey", "USD", "/v1", "https:", "/proj/a"] {
            assert!(!disk.contains(secret), "{secret}");
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }

        // A new process, any page of the board: the scope alone decides.
        let sites = BoardPermissionsStore::at(file.clone()).load_for(&scope);
        assert_eq!(sites, [FX_SITE]);
        let access = BoardAccess::new(sites, None);
        assert!(access.permits(FX_URL));
        assert!(access.permits("https://api.freecurrencyapi.com/v1/status?base_currency=EUR"));

        for other in [
            chat_scope("/proj/a", "sess-2", "fx-desk"),
            chat_scope("/proj/b", "sess-1", "fx-desk"),
            chat_scope("/proj/a", "sess-1", "other"),
            saved_scope("uuid-1"),
        ] {
            assert!(store.load_for(&other).is_empty());
        }
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_version_1_file_gives_no_access_and_goes() {
        let dir = test_dir("version-1");
        let file = dir.join("board-permissions.json");
        let store = BoardPermissionsStore::at(file.clone());
        let scope = chat_scope("/proj/a", "sess-1", "fx-desk");
        let (key, session) = (scope.scope_key(), scope.session_key().unwrap());
        let old = serde_json::json!({"version": 1, "grants": [{
            "scope_key": key, "session_key": session, "content_hash": "aa",
            "grant": {
                "id": "01", "host": FX_SITE, "salt": "02", "url_digest": "03",
                "safe_label": "https://api.freecurrencyapi.com/v1/latest?apikey=…",
            },
        }]});
        fs::write(&file, old.to_string()).unwrap();
        assert!(store.load_for(&scope).is_empty());
        assert!(!file.exists());
        // One from a later Flux stays: that Flux may come back.
        fs::write(&file, r#"{"version": 3, "grants": []}"#).unwrap();
        assert!(store.load_for(&scope).is_empty());
        assert!(file.exists());

        // Even with today's fields a version 1 entry is not a consent to the site.
        let mixed = serde_json::json!({"version": 1, "grants": [{
            "scope_key": key, "session_key": session, "site": FX_SITE,
        }]});
        fs::write(&file, mixed.to_string()).unwrap();
        assert!(store.load_for(&scope).is_empty());

        fs::write(&file, old.to_string()).unwrap();
        store.add(&saved_scope("uuid-1"), "cdn.example.com");
        let disk = fs::read_to_string(&file).unwrap();
        assert!(disk.contains("\"version\": 2") && !disk.contains(FX_SITE));
        assert!(store.load_for(&scope).is_empty());
        assert_eq!(store.load_for(&saved_scope("uuid-1")), ["cdn.example.com"]);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn revoke_forget_session_and_reject_local_preview() {
        let dir = test_dir("revoke");
        let file = dir.join("board-permissions.json");
        let store = BoardPermissionsStore::at(file.clone());

        // Local preview is never stored.
        let preview = chat_scope("/proj/a", "sess-1", PREVIEW_ID);
        store.add(&preview, FX_SITE);
        assert!(!file.exists());
        assert!(store.load_for(&preview).is_empty());

        // Revoking one site keeps the others, the last one takes the file away.
        let saved = saved_scope("saved-uuid");
        store.add(&saved, FX_SITE);
        store.add(&saved, "cdn.example.com");
        store.revoke(&saved, FX_SITE);
        assert_eq!(store.load_for(&saved), ["cdn.example.com"]);
        store.forget_scope(&saved);
        assert!(!file.exists());

        // Deleting a chat session forgets all boards in that chat, leaving other chats intact.
        let s1 = chat_scope("/proj/a", "sess-1", "b1");
        let s2 = chat_scope("/proj/a", "sess-2", "b1");
        store.add(&s1, FX_SITE);
        store.add(&s2, FX_SITE);
        store.forget_chat_session("/proj/a", "claude", "sess-1");
        assert!(store.load_for(&s1).is_empty());
        assert_eq!(store.load_for(&s2), [FX_SITE]);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_common_list_is_apart_from_the_boards_own() {
        let dir = test_dir("shared");
        let file = dir.join("board-permissions.json");
        let store = BoardPermissionsStore::at(file.clone());
        let chat = chat_scope("/proj/a", "sess-1", "fx-desk");
        let saved = saved_scope("uuid-1");
        store.add(&chat, FX_SITE);
        store.add(&saved, FX_SITE);
        assert!(store.load_for(&BoardPermissionScope::Shared).is_empty());
        store.add(&BoardPermissionScope::Shared, FX_SITE);
        store.add(&BoardPermissionScope::Shared, "cdn.example.com");

        // A closed board and a deleted chat take only their own lists with them.
        store.forget_scope(&saved);
        store.forget_chat_session("/proj/a", "claude", "sess-1");
        assert!(store.load_for(&chat).is_empty() && store.load_for(&saved).is_empty());
        let reopened = BoardPermissionsStore::at(file);
        assert_eq!(
            reopened.load_for(&BoardPermissionScope::Shared),
            [FX_SITE, "cdn.example.com"]
        );

        // One board loses a site alone, all of them together.
        store.add(&chat, FX_SITE);
        store.add(&saved, FX_SITE);
        store.revoke(&chat, FX_SITE);
        assert!(store.load_for(&chat).is_empty());
        assert_eq!(store.load_for(&saved), [FX_SITE]);
        store.revoke_everywhere(FX_SITE);
        assert!(store.load_for(&saved).is_empty());
        assert_eq!(
            store.load_for(&BoardPermissionScope::Shared),
            ["cdn.example.com"]
        );
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn the_file_keeps_the_last_512_entries() {
        let dir = test_dir("limit");
        let store = BoardPermissionsStore::at(dir.join("board-permissions.json"));
        let scope = saved_scope("uuid-1");
        let site = |n: usize| format!("s{n}.example.com");
        let grants = (0..MAX_GRANTS)
            .map(|n| StoredGrant {
                scope_key: scope.scope_key(),
                session_key: None,
                site: site(n),
            })
            .collect();
        let full = PermissionsFile {
            version: FORMAT_VERSION,
            grants,
        };
        write_file(store.path.as_deref().unwrap(), &full).unwrap();
        store.add(&scope, &site(MAX_GRANTS));
        let sites = store.load_for(&scope);
        assert_eq!(sites.len(), MAX_GRANTS);
        assert_eq!(sites.first(), Some(&site(1)));
        assert_eq!(sites.last(), Some(&site(MAX_GRANTS)));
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
