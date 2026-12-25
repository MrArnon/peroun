//! `extensions.json`: the health interval and commands, and which keychain entry belongs to which
//! server. It holds names only, never a value, and is never sent to the webview whole.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use peroun_cli::command::Scope;

use super::folders;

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

impl HealthCommand {
    /// For the webview: arguments go through the same redaction as MCP rows.
    #[must_use]
    pub fn redacted(&self) -> HealthCommand {
        HealthCommand {
            program: self.program.clone(),
            args: peroun_cli::mcp::redact_args(&self.args),
        }
    }
}

impl HealthSettings {
    #[must_use]
    pub fn redacted(&self) -> HealthSettings {
        HealthSettings {
            interval_minutes: self.interval_minutes,
            commands: self
                .commands
                .iter()
                .map(|(server, command)| (server.clone(), command.redacted()))
                .collect(),
        }
    }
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
    /// `key` is the probe's [`folders::key`], computed once per lookup.
    fn is(&self, server: &str, scope: Scope, key: Option<&str>) -> bool {
        self.server == server
            && self.scope == scope
            && self.folder.as_deref().map(folders::key).as_deref() == key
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
        let key = folder.map(folders::key);
        self.keychain_entries
            .iter()
            .rev()
            .find(|r| r.is(server, scope, key.as_deref()))
    }

    pub fn add_record(&mut self, record: KeychainRecord) {
        self.keychain_entries.push(record);
    }

    /// Drops every record for the same server, scope and folder except `keep`'s; returns
    /// their entries.
    pub fn drop_older(
        &mut self,
        (server, scope, folder): &(String, Scope, Option<String>),
        keep: &str,
    ) -> Vec<String> {
        let key = folder.as_deref().map(folders::key);
        let (older, rest) = std::mem::take(&mut self.keychain_entries)
            .into_iter()
            .partition(|r| r.is(server, *scope, key.as_deref()) && r.entry != keep);
        self.keychain_entries = rest;
        older.into_iter().map(|r: KeychainRecord| r.entry).collect()
    }

    pub fn drop_entry(&mut self, entry: &str) {
        self.keychain_entries.retain(|r| r.entry != entry);
    }
}

/// Whether a write may replace the file on disk.
enum Disk {
    /// Missing, or read whole.
    Ours,
    /// Unreadable at start: it may hold the only map to keychain entries, so it is set aside
    /// before anything replaces it.
    Unreadable,
    /// Set aside in this run.
    Kept,
}

struct State {
    file: SettingsFile,
    disk: Disk,
}

/// Why a change was not saved; `None` is a plain write failure.
#[derive(Debug)]
pub(crate) struct NotSaved(pub Option<String>);

impl NotSaved {
    pub fn message_or(self, plain: &str) -> String {
        self.0.unwrap_or_else(|| plain.to_string())
    }
}

const BACKUPS_KEPT: usize = 3;
const NOT_KEPT: &str = "The extension settings file could not be read and could not be set \
                        aside, so Peroun left it unchanged.";

/// The file and its last good contents. A missing or unreadable file reads as the defaults.
pub(crate) struct Settings {
    path: PathBuf,
    current: Mutex<State>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Settings {
    pub fn open(path: PathBuf) -> Settings {
        let (file, disk) = match std::fs::read(&path) {
            Err(e) if is_missing(&e) => (SettingsFile::default(), Disk::Ours),
            Err(_) => (SettingsFile::default(), Disk::Unreadable),
            Ok(bytes) => match serde_json::from_slice::<SettingsFile>(&bytes) {
                Ok(file) if file.version <= VERSION => (file, Disk::Ours),
                _ => (SettingsFile::default(), Disk::Unreadable),
            },
        };
        Settings {
            path,
            current: Mutex::new(State { file, disk }),
        }
    }

    pub fn read<T>(&self, f: impl FnOnce(&SettingsFile) -> T) -> T {
        f(&lock(&self.current).file)
    }

    /// Applies `f` and writes the result; on a failure nothing changes. The first write after an
    /// unreadable start sets the old file aside and is refused, so the user learns of it.
    pub fn update<T>(&self, f: impl FnOnce(&mut SettingsFile) -> T) -> Result<T, NotSaved> {
        let mut current = lock(&self.current);
        if matches!(current.disk, Disk::Unreadable) {
            match set_aside(&self.path) {
                Err(_) => return Err(NotSaved(Some(NOT_KEPT.to_string()))),
                Ok(None) => current.disk = Disk::Ours,
                Ok(Some(kept)) => {
                    let message = format!(
                        "The extension settings file could not be read; it was kept as {kept}. \
                         Try again to save new settings."
                    );
                    current.disk = Disk::Kept;
                    return Err(NotSaved(Some(message)));
                }
            }
        }
        let mut next = current.file.clone();
        let out = f(&mut next);
        next.version = VERSION;
        write_atomic(&self.path, &next).map_err(|_| NotSaved(None))?;
        current.file = next;
        Ok(out)
    }
}

/// Nothing is there to keep, as when a parent of the path is a file.
fn is_missing(e: &std::io::Error) -> bool {
    matches!(
        e.kind(),
        std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
    )
}

/// Renames the file to `<name>.corrupt-<ms>[-<n>]` and keeps the newest [`BACKUPS_KEPT`] of
/// them; `None` when the file is gone already.
fn set_aside(path: &Path) -> std::io::Result<Option<String>> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(std::io::Error::other("no folder for the settings file"));
    };
    let prefix = format!("{}.corrupt-", name.to_string_lossy());
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let mut kept = format!("{prefix}{ms}");
    let mut n = 0;
    while std::fs::symlink_metadata(dir.join(&kept)).is_ok() {
        n += 1;
        kept = format!("{prefix}{ms}-{n}");
    }
    match std::fs::rename(path, dir.join(&kept)) {
        Err(e) if is_missing(&e) => return Ok(None),
        other => other?,
    }
    prune_backups(dir, &prefix);
    Ok(Some(kept))
}

fn backup_order(suffix: &str) -> Option<(u128, u32)> {
    let (ms, n) = suffix.split_once('-').unwrap_or((suffix, "0"));
    Some((ms.parse().ok()?, n.parse().ok()?))
}

fn prune_backups(dir: &Path, prefix: &str) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut backups: Vec<((u128, u32), PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let order = backup_order(name.strip_prefix(prefix)?)?;
            Some((order, e.path()))
        })
        .collect();
    backups.sort_by_key(|b| std::cmp::Reverse(b.0));
    for (_, old) in backups.into_iter().skip(BACKUPS_KEPT) {
        let _ = std::fs::remove_file(old);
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

    fn backups(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("extensions.json.corrupt-"))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn an_unreadable_file_is_kept_before_any_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("extensions.json");
        let original = b"{ \"keychainEntries\": [ { \"entry\": \"mcp-1\" ";
        std::fs::write(&path, original).unwrap();
        let settings = Settings::open(path.clone());
        assert_eq!(
            settings.read(SettingsFile::health),
            SettingsFile::default().health()
        );

        let refused = settings.update(|s| s.set_interval(5)).unwrap_err();
        let message = refused.message_or("");
        let kept = backups(dir.path());
        assert_eq!(kept.len(), 1);
        assert!(
            message.contains(&format!("it was kept as {}", kept[0])),
            "{message}"
        );
        assert!(
            !message.contains(&*dir.path().to_string_lossy()),
            "{message}"
        );
        assert_eq!(std::fs::read(dir.path().join(&kept[0])).unwrap(), original);
        assert!(!path.exists());
        assert_eq!(settings.read(|s| s.health().interval_minutes), 0);

        settings.update(|s| s.set_interval(5)).unwrap();
        assert_eq!(settings.read(|s| s.health().interval_minutes), 5);
        assert_eq!(std::fs::read(dir.path().join(&kept[0])).unwrap(), original);
        assert_eq!(
            Settings::open(path).read(|s| s.health().interval_minutes),
            5
        );
    }

    #[test]
    fn a_newer_version_is_kept_too() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("extensions.json");
        std::fs::write(&path, r#"{"version":2,"intervalMinutes":15}"#).unwrap();
        let settings = Settings::open(path);
        assert_eq!(settings.read(|s| s.health().interval_minutes), 0);
        assert!(settings.update(|s| s.set_interval(5)).is_err());
        assert_eq!(backups(dir.path()).len(), 1);
    }

    #[test]
    fn only_the_newest_three_backups_stay() {
        let dir = tempfile::tempdir().unwrap();
        for old in ["1", "2", "3", "3-1"] {
            std::fs::write(
                dir.path().join(format!("extensions.json.corrupt-{old}")),
                old,
            )
            .unwrap();
        }
        std::fs::write(dir.path().join("extensions.json.corrupt-notes"), "").unwrap();
        let path = dir.path().join("extensions.json");
        std::fs::write(&path, "not json").unwrap();
        let settings = Settings::open(path);
        assert!(settings.update(|s| s.set_interval(5)).is_err());
        let left = backups(dir.path());
        assert_eq!(left.len(), 4, "{left:?}");
        assert!(left.contains(&"extensions.json.corrupt-3".to_string()));
        assert!(left.contains(&"extensions.json.corrupt-3-1".to_string()));
        assert!(
            left.contains(&"extensions.json.corrupt-notes".to_string()),
            "not a backup"
        );
        assert!(!left.contains(&"extensions.json.corrupt-2".to_string()));
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_set_aside_is_never_replaced() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("extensions.json");
        std::fs::write(&path, "not json").unwrap();
        let settings = Settings::open(path.clone());
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o500)).unwrap();
        let refused = settings.update(|s| s.set_interval(5));
        let again = settings.update(|s| s.set_interval(5));
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(refused.unwrap_err().message_or(""), NOT_KEPT);
        assert!(again.is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not json");
        assert!(backups(dir.path()).is_empty());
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

    fn local(folder: &str) -> KeychainRecord {
        KeychainRecord {
            server: "s".into(),
            scope: Scope::Local,
            folder: Some(folder.into()),
            entry: "mcp-a".into(),
            env_names: vec![],
            header_names: vec![],
        }
    }

    fn finds(stored: &str, asked: &str) -> bool {
        let mut file = SettingsFile::default();
        file.add_record(local(stored));
        let found = file.record("s", Scope::Local, Some(asked)).is_some();
        let key = ("s".to_string(), Scope::Local, Some(asked.to_string()));
        assert_eq!(found, file.drop_older(&key, "other").len() == 1, "{stored}");
        found
    }

    #[test]
    fn any_spelling_of_a_folder_finds_its_record() {
        let dir = tempfile::tempdir().unwrap();
        let work = dir.path().join("work");
        std::fs::create_dir(&work).unwrap();
        std::fs::create_dir(dir.path().join("other")).unwrap();
        let real = folders::canonical(&work).unwrap();
        let real = real.to_string_lossy().into_owned();
        let sep = std::path::MAIN_SEPARATOR;
        let mut spellings = vec![
            work.to_string_lossy().into_owned(),
            std::fs::canonicalize(&work)
                .unwrap()
                .to_string_lossy()
                .into_owned(),
            format!("{real}{sep}"),
            format!("{real}{sep}.{sep}"),
            format!("{}{sep}..{sep}work", dir.path().join("other").display()),
        ];
        #[cfg(unix)]
        {
            let link = dir.path().join("link");
            std::os::unix::fs::symlink(&work, &link).unwrap();
            spellings.push(link.to_string_lossy().into_owned());
        }
        if cfg!(windows) {
            spellings.push(format!(r"\\?\{real}"));
            spellings.push(real.to_uppercase());
            spellings.push(real.replace('\\', "/"));
        }
        for stored in &spellings {
            assert!(finds(stored, &real), "{stored} against {real}");
            assert!(finds(&real, stored), "{real} against {stored}");
        }
        let other = dir.path().join("other").to_string_lossy().into_owned();
        assert!(!finds(&other, &real));
    }

    #[test]
    fn a_deleted_folder_is_matched_by_its_text() {
        let dir = tempfile::tempdir().unwrap();
        let gone = dir.path().join("gone").to_string_lossy().into_owned();
        let sep = std::path::MAIN_SEPARATOR;
        assert!(finds(&format!("{gone}{sep}"), &gone));
        assert!(!finds(&format!("{gone}2"), &gone));
        if cfg!(windows) {
            assert!(finds(&format!(r"\\?\{gone}"), &gone.to_uppercase()));
        }
    }

    #[test]
    fn a_record_without_a_folder_never_matches_one_with_a_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().to_string_lossy().into_owned();
        for scope in [Scope::User, Scope::Local] {
            let mut file = SettingsFile::default();
            file.add_record(KeychainRecord {
                scope,
                folder: None,
                ..local("")
            });
            assert!(file.record("s", scope, Some(&folder)).is_none());
            let key = ("s".to_string(), scope, Some(folder.clone()));
            assert!(file.drop_older(&key, "other").is_empty());
            assert!(file.record("s", scope, None).is_some());
        }
        let mut file = SettingsFile::default();
        file.add_record(local(&folder));
        assert!(file.record("s", Scope::Local, None).is_none());
        let key = ("s".to_string(), Scope::Local, None);
        assert!(file.drop_older(&key, "other").is_empty());
    }

    #[test]
    fn a_relative_folder_is_never_resolved_against_the_process_folder() {
        let here = std::env::current_dir().unwrap();
        let here = folders::canonical(&here).unwrap();
        let here = here.to_string_lossy().into_owned();
        for relative in [".", "src", "./src"] {
            assert!(!finds(relative, &here), "{relative}");
            assert!(!finds(&here, relative), "{relative}");
        }
        assert!(finds("src", "./src/"), "the same text still matches");
    }
}
