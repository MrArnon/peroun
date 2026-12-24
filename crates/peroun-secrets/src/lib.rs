//! Secret storage for connection profiles and MCP servers.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

mod helper;
pub use helper::{MCP_HELPER, install_helper};

pub const SERVICE: &str = "dev.peroun.desktop";

pub trait SecretStore {
    fn get(&self, id: &str) -> Result<Option<String>, String>;
    fn set(&self, id: &str, secret: &str) -> Result<(), String>;
    fn delete(&self, id: &str) -> Result<(), String>;
}

/// The operating system keychain: one entry per id under [`SERVICE`].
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

/// Profile ids end up in a shell command, so only plain identifiers are allowed.
pub fn valid_profile_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// A profile id that can name a keychain entry: never in the MCP entries' `mcp-` namespace,
/// in any case, since some keychains compare account names without case.
pub fn is_profile_key_id(id: &str) -> bool {
    valid_profile_id(id)
        && !id
            .get(..MCP_PREFIX.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(MCP_PREFIX))
}

/// Environment values and headers saved for one MCP server.
#[derive(Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct McpSecrets {
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
}

impl std::fmt::Debug for McpSecrets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpSecrets")
            .field("env", &self.env.keys().collect::<Vec<_>>())
            .field("headers", &self.headers.keys().collect::<Vec<_>>())
            .finish()
    }
}

impl McpSecrets {
    pub fn is_empty(&self) -> bool {
        self.env.is_empty() && self.headers.is_empty()
    }

    /// Whether every name and value can be handed to a program or sent as a header.
    pub fn is_sendable(&self) -> bool {
        let env_ok = self.env.iter().all(|(name, value)| {
            !name.is_empty() && !name.contains(['=', '\0']) && !value.contains('\0')
        });
        let headers_ok = self.headers.iter().all(|(name, value)| {
            !name.is_empty()
                && !name.contains([':', '\r', '\n', '\0'])
                && !value.contains(['\r', '\n', '\0'])
        });
        env_ok && headers_ok
    }
}

const MCP_PREFIX: &str = "mcp-";
const MCP_DIGITS: usize = 24;

/// A fresh keychain entry id for an MCP server: `mcp-` and 24 lowercase hex digits.
pub fn new_mcp_entry_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU32, Ordering};

    static SALT: OnceLock<u32> = OnceLock::new();
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let salt = *SALT.get_or_init(|| {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(now_nanos());
        h.finish() as u32
    });
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(now_nanos());
    h.write_u32(count);
    // The low part is unique per call in this process; the high part is random.
    format!("{MCP_PREFIX}{:016x}{:08x}", h.finish(), count ^ salt)
}

fn now_nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos())
}

pub fn is_mcp_entry_id(id: &str) -> bool {
    id.strip_prefix(MCP_PREFIX).is_some_and(|digits| {
        digits.len() == MCP_DIGITS
            && digits
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

const NOT_MCP: &str = "not an MCP entry";

fn check_mcp_id(id: &str) -> Result<(), String> {
    if is_mcp_entry_id(id) {
        Ok(())
    } else {
        Err(NOT_MCP.to_string())
    }
}

// Store errors are replaced by fixed phrases, so no value can travel in one.
pub fn save_mcp(store: &dyn SecretStore, id: &str, secrets: &McpSecrets) -> Result<(), String> {
    check_mcp_id(id)?;
    let text =
        serde_json::to_string(secrets).map_err(|_| "could not encode the secrets".to_string())?;
    store
        .set(id, &text)
        .map_err(|_| "could not save to the keychain".to_string())
}

pub fn load_mcp(store: &dyn SecretStore, id: &str) -> Result<Option<McpSecrets>, String> {
    check_mcp_id(id)?;
    let Some(text) = store
        .get(id)
        .map_err(|_| "could not read the keychain".to_string())?
    else {
        return Ok(None);
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|_| "the saved secrets are not readable".to_string())
}

pub fn delete_mcp(store: &dyn SecretStore, id: &str) -> Result<(), String> {
    check_mcp_id(id)?;
    store
        .delete(id)
        .map_err(|_| "could not delete from the keychain".to_string())
}

#[derive(Default)]
pub struct MemoryStore {
    secrets: Mutex<HashMap<String, String>>,
}

impl std::fmt::Debug for MemoryStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "MemoryStore {{ entries: {} }}", self.map().len())
    }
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
    fn memory_store_debug_hides_secrets() {
        let store = MemoryStore::new();
        store.set("p1", "sk-test-not-real").unwrap();
        let text = format!("{store:?}");
        assert!(!text.contains("sk-test-not-real"));
        assert!(text.contains('1'));
    }

    #[test]
    fn profile_ids_are_plain_identifiers() {
        for ok in ["inherit", "a-b_C9", &"x".repeat(64)] {
            assert!(valid_profile_id(ok), "{ok}");
        }
        for bad in [
            "",
            "a b",
            "a;b",
            "$(x)",
            "`x`",
            "a\"b",
            "x; touch pwned",
            &"x".repeat(65),
        ] {
            assert!(!valid_profile_id(bad), "{bad}");
        }
    }

    #[cfg(debug_assertions)]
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
