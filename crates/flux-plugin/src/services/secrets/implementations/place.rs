use crate::services::secrets::{Place, Secrets, Store, with_plain_file};

/// The store's own entry, which no plugin's service can be (Flux 0.3.0 marked there when it moved
/// the keychain's secrets). Never read, written or removed as a secret.
pub(in crate::services::secrets) const META: &str = "flux";

impl Place<'_> {
    pub(in crate::services::secrets) fn current() -> Self {
        let file = std::env::var_os("FLUX_PLUGIN_SECRETS_FILE").filter(|file| !file.is_empty());
        match file {
            Some(file) => Place::PlainFile(file.into()),
            None => Place::Store(Store::user()),
        }
    }

    pub(in crate::services::secrets) fn change<T>(
        &self,
        change: impl FnOnce(&mut Secrets) -> T,
    ) -> Result<T, String> {
        match self {
            Place::Store(store) => store.change(change),
            Place::PlainFile(file) => with_plain_file(file, change),
        }
    }

    pub(in crate::services::secrets) fn get(
        &self,
        service: &str,
        account: &str,
    ) -> Result<Option<String>, String> {
        if service == META {
            return Ok(None);
        }
        self.change(|secrets| {
            secrets
                .get(service)
                .and_then(|accounts| accounts.get(account))
                .cloned()
        })
    }

    pub(in crate::services::secrets) fn set(
        &self,
        service: &str,
        account: &str,
        secret: &str,
    ) -> Result<(), String> {
        if service == META {
            return Err("not a plugin's secret".into());
        }
        self.change(|secrets| {
            secrets
                .entry(service.to_string())
                .or_default()
                .insert(account.to_string(), secret.to_string());
        })
    }

    pub(in crate::services::secrets) fn delete(
        &self,
        service: &str,
        account: &str,
    ) -> Result<(), String> {
        if service == META {
            return Ok(());
        }
        self.change(|secrets| {
            if let Some(accounts) = secrets.get_mut(service) {
                accounts.remove(account);
            }
        })
    }

    pub(in crate::services::secrets) fn delete_all(&self, service: &str) -> Result<(), String> {
        if service == META {
            return Ok(());
        }
        self.change(|secrets| {
            secrets.remove(service);
        })
    }
}
