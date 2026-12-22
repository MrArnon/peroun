//! Secret storage for connection profiles.

use std::collections::HashMap;
use std::sync::Mutex;

pub const SERVICE: &str = "dev.peroun.desktop";

pub trait SecretStore {
    fn get(&self, id: &str) -> Result<Option<String>, String>;
    fn set(&self, id: &str, secret: &str) -> Result<(), String>;
    fn delete(&self, id: &str) -> Result<(), String>;
}

/// The operating system keychain: one entry per profile id under [`SERVICE`].
#[derive(Debug, Clone, Copy, Default)]
pub struct KeyringStore;

fn entry(id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, id).map_err(|e| e.to_string())
}

impl SecretStore for KeyringStore {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        match entry(id)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn set(&self, id: &str, secret: &str) -> Result<(), String> {
        entry(id)?.set_password(secret).map_err(|e| e.to_string())
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        match entry(id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

#[derive(Debug, Default)]
pub struct MemoryStore {
    secrets: Mutex<HashMap<String, String>>,
}

impl MemoryStore {
    pub fn new() -> MemoryStore {
        MemoryStore::default()
    }

    fn map(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
        self.secrets
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl SecretStore for MemoryStore {
    fn get(&self, id: &str) -> Result<Option<String>, String> {
        Ok(self.map().get(id).cloned())
    }

    fn set(&self, id: &str, secret: &str) -> Result<(), String> {
        self.map().insert(id.to_string(), secret.to_string());
        Ok(())
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        self.map().remove(id);
        Ok(())
    }
}

/// Reads `{ "<id>": "<secret>" }` from a JSON file; debug builds only, for tests.
#[cfg(debug_assertions)]
pub fn file_secret(path: &std::path::Path, id: &str) -> Result<Option<String>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let map: HashMap<String, String> = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    Ok(map.get(id).cloned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyring_store_uses_the_mock_backend() {
        keyring::set_default_credential_builder(keyring::mock::default_credential_builder());
        let store = KeyringStore;
        assert_eq!(store.get("p1").unwrap(), None);
        store.set("p1", "x").unwrap();
        store.delete("p1").unwrap();
    }

    #[test]
    fn file_secret_reads_by_id() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("s.json");
        std::fs::write(&file, r#"{"a":"1"}"#).unwrap();
        assert_eq!(file_secret(&file, "a").unwrap().as_deref(), Some("1"));
        assert_eq!(file_secret(&file, "b").unwrap(), None);
        assert!(file_secret(&dir.path().join("none.json"), "a").is_err());
        std::fs::write(&file, "nope").unwrap();
        assert!(file_secret(&file, "a").is_err());
    }
}
