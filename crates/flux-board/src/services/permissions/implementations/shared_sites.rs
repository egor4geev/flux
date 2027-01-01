use flux_base::settings;
use gpui::{App, Global};

use crate::api::BoardPermissionScope;
use crate::services::permissions::structs::board_permissions_store::BoardPermissionsStore;
use crate::services::permissions::structs::shared_sites::SharedSites;

impl Global for SharedSites {}

impl SharedSites {
    /// Reads the list once, when Flux starts.
    pub fn init(cx: &mut App) {
        cx.set_global(Self::read(BoardPermissionsStore::open_default()));
    }

    /// The list, in force or waiting for the user to turn it on.
    pub fn all(cx: &App) -> &[String] {
        cx.try_global::<Self>().map_or(&[], |shared| &shared.sites)
    }

    /// The list while the user keeps one for every board (Settings → Boards); `None`: each board has
    /// its own.
    pub fn in_force(cx: &App) -> Option<Vec<String>> {
        settings::shared_board_sites(cx).then(|| Self::all(cx).to_vec())
    }

    /// Every board opens the site from now on.
    pub fn allow(site: &str, cx: &mut App) {
        cx.global_mut::<Self>().add(site);
    }

    /// No board opens the site without a question any more, one that had it in its own list too.
    pub fn revoke(site: &str, cx: &mut App) {
        cx.global_mut::<Self>().remove(site);
    }

    fn read(store: BoardPermissionsStore) -> Self {
        let sites = store.load_for(&BoardPermissionScope::Shared);
        Self { store, sites }
    }

    fn add(&mut self, site: &str) {
        if !self.sites.iter().any(|known| known == site) {
            self.sites.push(site.to_owned());
            self.store.add(&BoardPermissionScope::Shared, site);
        }
    }

    fn remove(&mut self, site: &str) {
        self.sites.retain(|known| known != site);
        self.store.revoke_everywhere(site);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_common_list_outlives_flux_and_takes_a_revoked_site_from_the_boards() {
        let dir = std::env::temp_dir().join(format!("flux-shared-sites-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = || BoardPermissionsStore::at(dir.join("board-permissions.json"));
        let board = BoardPermissionScope::Saved {
            saved_board_id: "uuid-1".into(),
        };
        store().add(&board, "own.example.com");
        store().add(&board, "both.example.com");

        // What one board was allowed is not allowed to every board.
        let mut shared = SharedSites::read(store());
        assert_eq!(shared.sites, [""; 0]);
        for site in ["both.example.com", "all.example.com", "all.example.com"] {
            shared.add(site);
        }
        let mut next_start = SharedSites::read(store());
        assert_eq!(next_start.sites, ["both.example.com", "all.example.com"]);
        assert_eq!(next_start.sites, shared.sites);

        next_start.remove("both.example.com");
        assert_eq!(next_start.sites, ["all.example.com"]);
        assert_eq!(SharedSites::read(store()).sites, ["all.example.com"]);
        assert_eq!(store().load_for(&board), ["own.example.com"]);
        std::fs::remove_dir_all(dir).ok();
    }
}
