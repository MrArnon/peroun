//! `extensions.json`: the health interval and commands, and which keychain entry belongs to which
//! server. It holds names only, never a value, and is never sent to the webview whole.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use peroun_cli::command::Scope;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthSettings {
    pub interval_minutes: u32,
    pub commands: BTreeMap<String, HealthCommand>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HealthCommand {
    pub program: String,
    pub args: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeychainRecord {
    pub server: String,
    pub scope: Scope,
    pub folder: Option<String>,
    pub entry: String,
    pub env_names: Vec<String>,
    pub header_names: Vec<String>,
}

impl KeychainRecord {
    fn is(&self, server: &str, scope: Scope, folder: Option<&str>) -> bool {
        self.server == server && self.scope == scope && self.folder.as_deref() == folder
    }
}

const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SettingsFile {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    interval_minutes: u32,
    #[serde(default)]
    health_commands: BTreeMap<String, HealthCommand>,
    #[serde(default)]
    keychain_entries: Vec<KeychainRecord>,
}

impl SettingsFile {
    pub fn health(&self) -> HealthSettings {
        HealthSettings {
            interval_minutes: self.interval_minutes,
            commands: self.health_commands.clone(),
        }
    }

    pub fn set_interval(&mut self, minutes: u32) {
        self.interval_minutes = minutes;
    }

    pub fn commands_mut(&mut self) -> &mut BTreeMap<String, HealthCommand> {
        &mut self.health_commands
    }

    /// The newest record for the server, so a stale one left by an outside removal never wins.
    pub fn record(
        &self,
        server: &str,
        scope: Scope,
        folder: Option<&str>,
    ) -> Option<&KeychainRecord> {
        self.keychain_entries
            .iter()
            .rev()
            .find(|r| r.is(server, scope, folder))
    }

    pub fn add_record(&mut self, record: KeychainRecord) {
        self.keychain_entries.push(record);
    }

    pub fn drop_entry(&mut self, entry: &str) {
        self.keychain_entries.retain(|r| r.entry != entry);
    }
}

/// The file and its last good contents. A missing or unreadable file reads as the defaults.
pub(crate) struct Settings {
    path: PathBuf,
    current: Mutex<SettingsFile>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Settings {
    pub fn open(path: PathBuf) -> Settings {
        let current = std::fs::read_to_string(&path)
            .ok()
            .and_then(|text| serde_json::from_str::<SettingsFile>(&text).ok())
            .unwrap_or_default();
        Settings {
            path,
            current: Mutex::new(current),
        }
    }

    pub fn read<T>(&self, f: impl FnOnce(&SettingsFile) -> T) -> T {
        f(&lock(&self.current))
    }

    /// Applies `f` and writes the result; on a write failure nothing changes.
    pub fn update<T>(&self, f: impl FnOnce(&mut SettingsFile) -> T) -> Result<T, ()> {
        let mut current = lock(&self.current);
        let mut next = current.clone();
        let out = f(&mut next);
        next.version = VERSION;
        write_atomic(&self.path, &next).map_err(|_| ())?;
        *current = next;
        Ok(out)
    }
}

fn write_atomic(path: &Path, file: &SettingsFile) -> std::io::Result<()> {
    let text = serde_json::to_vec_pretty(file).map_err(std::io::Error::other)?;
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .ok_or_else(|| std::io::Error::other("no folder for the settings file"))?;
    std::fs::create_dir_all(dir)?;
    let name = path
        .file_name()
        .map_or_else(Default::default, |n| n.to_string_lossy().into_owned());
    let digits = peroun_secrets::new_mcp_entry_id();
    let tmp = dir.join(format!(".{name}.{}.tmp", digits.trim_start_matches("mcp-")));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let written = opts.open(&tmp).and_then(|mut out| {
        out.write_all(&text)?;
        out.sync_all()
    });
    let renamed = written.and_then(|()| std::fs::rename(&tmp, path));
    if renamed.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    renamed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_write_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("file");
        std::fs::write(&blocker, "").unwrap();
        let settings = Settings::open(blocker.join("extensions.json"));
        assert!(settings.update(|s| s.set_interval(5)).is_err());
        assert_eq!(settings.read(|s| s.health().interval_minutes), 0);
        assert!(
            Settings::open(PathBuf::new())
                .update(|s| s.set_interval(5))
                .is_err()
        );
    }

    #[test]
    fn newest_record_wins_and_drop_removes_by_entry() {
        let record = |entry: &str| KeychainRecord {
            server: "s".into(),
            scope: Scope::User,
            folder: None,
            entry: entry.into(),
            env_names: vec![],
            header_names: vec![],
        };
        let mut file = SettingsFile::default();
        file.add_record(record("mcp-a"));
        file.add_record(record("mcp-b"));
        assert_eq!(file.record("s", Scope::User, None).unwrap().entry, "mcp-b");
        assert!(file.record("s", Scope::Local, None).is_none());
        file.drop_entry("mcp-b");
        assert_eq!(file.record("s", Scope::User, None).unwrap().entry, "mcp-a");
    }
}
