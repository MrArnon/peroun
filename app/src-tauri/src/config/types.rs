//! The configuration view's shared types, the host's limits and fixed lines, and the state the
//! commands share.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use peroun_config::{Category, ItemKind, Level, Problem};
use peroun_paths::Env;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{backups, ids, off, others, plugin_items, previews, rulings, watch};
use crate::LiveSession;
use crate::changes::FileDiff;
use crate::profiles::{Profile, ProfileStore};
use crate::viewer::access::ViewerState;

pub const MAX_OFF_HOOKS: usize = 1_000;
pub const MAX_PEROUN_CONFIG_BYTES: u64 = 1_048_576;
pub const MAX_RUN_SECS: u64 = 60;
pub const RUN_KILL_GRACE: Duration = Duration::from_secs(1);
pub const MAX_RUN_OUTPUT_BYTES: usize = 65_536;
pub const MAX_CONFIG_IDS: u32 = 4_096;
pub const MAX_PREVIEWS: usize = 16;
pub const PREVIEW_TTL: Duration = Duration::from_secs(600);
pub const BACKUPS_PER_FILE: usize = 10;
pub const MAX_BACKUP_BYTES: u64 = 67_108_864;
pub const MIN_MASKED_VALUE_CHARS: usize = 8;
pub const MAX_CONFIRM_CHARS: u32 = 4_000;
pub const MAX_CONFIRM_LINES: u32 = 40;
pub const MAX_IMPORT_BYTES_TOTAL: u64 = 16_777_216;
pub const OUTSIDE_POLL_MS: u64 = 5_000;
pub const OUTSIDE_SETTLE_POLLS: u32 = 2;
pub const MAX_WATCHED_FOLDERS: usize = 64;
pub const MAX_SAMPLE_HISTORY: usize = 2_000;
pub const MAX_FUNC_CONTEXT_BYTES: usize = 80;
pub const MAX_DELETED_LISTED: usize = 1_000;
pub const MAX_PROFILE_NAME_CHARS: usize = 64;

/// Variables a test-run's child never gets: agent sockets that would hand it the owner's keys.
/// An entry starting with `_` matches as a suffix.
pub const RUN_DROP_VARS: &[&str] = &[
    "SSH_AUTH_SOCK",
    "SSH_AGENT_PID",
    "GPG_AGENT_INFO",
    "_AGENT_SOCK",
];

pub const TEXT_NOT_KNOWN: &str = "Not a folder Peroun knows";
pub const TEXT_OUTSIDE: &str = "This file is outside the agent's configuration folders";
pub const TEXT_MANAGED: &str = "Managed settings are read-only";
pub const TEXT_LINKS_OUT: &str =
    "This file links outside the agent's folders; edit it where it lives";
pub const TEXT_CONFLICT: &str = "The file changed since it was read; review it again";
pub const TEXT_SECRET_FILE: &str =
    "This file holds values that look like secrets, so it opens only in the forms";
pub const TEXT_TOO_LARGE: &str = "Too large to edit here";
/// `{key}` is the key path set twice.
pub const TEXT_DUPLICATE: &str = "This file sets `{key}` twice; edit it as text";
pub const TEXT_EXISTS: &str = "A file of that name exists";
pub const TEXT_SKILL_FILES: &str = "This skill has other files; delete it in your file manager";
pub const TEXT_NO_SHELL: &str = "Test runs need the shell the agent uses, which was not found";
pub const TEXT_FALLBACK: &str =
    "The agent's own order could not be read; this is the documented order";
/// `{list}` is the changed categories, joined.
pub const TEXT_NOTICE_RESTART: &str = "Agent configuration changed ({list}). Restart the session \
                                       to use it: Session menu, Restart session.";
pub const TEXT_NOTICE_NOW: &str = "Agent configuration changed ({list}); this session uses it now.";
pub const TEXT_NOTICE_NEW: &str = "Agent configuration changed ({list}). New sessions use it; \
                                   this one keeps what it started with.";
pub const TEXT_NO_BYPASS: &str = "Peroun does not set the mode that skips every permission \
                                  prompt; change it outside Peroun if you mean to";
pub const TEXT_MASK_SENT: &str = "A hidden value cannot be sent back; replace it";
pub const TEXT_LOCAL_KINDS: &str = "The local level holds only settings and instructions";
pub const TEXT_OTHER_CONFIG_DIR: &str =
    "The agent reads its user settings from another folder; Peroun does not edit this one";
pub const TEXT_SAME_FILE: &str = "This is the user level's file";
pub const TEXT_HOOK_CHANGED: &str = "The hook changed since it was read; review it again";
pub const TEXT_REVIEW_EXPIRED: &str = "The review expired; review it again";
pub const TEXT_RUN_BUSY: &str = "A test run is already running";
pub const TEXT_NOT_RUNNABLE: &str = "This hook cannot be test-run";
pub const TEXT_OUTPUT_OPEN: &str = "Output still open; stopped reading";
pub const TEXT_NOT_SANDBOX: &str =
    "This is not a sandbox: the command can read and change your files";
pub const TEXT_UNPLACED: &str =
    "Peroun cannot tell how the agent reads this file; edit it outside Peroun";
pub const TEXT_CONFIRM_TOO_LONG: &str =
    "This change is too long to confirm here; save it in smaller parts";

/// `{list}` is the changed categories, joined.
pub const TEXT_NOTICE_OUTSIDE: &str = "Agent configuration changed outside Peroun ({list}). \
                                       Restart the session to use it: Session menu, Restart \
                                       session.";
pub const TEXT_NOTICE_OUTSIDE_NEW: &str = "Agent configuration changed outside Peroun ({list}). \
                                           New sessions use it; this one keeps what it started \
                                           with.";
/// `{id}` is the plugin's id.
pub const TEXT_PLUGIN_READ_ONLY: &str = "Part of plugin `{id}`; change it through the plugin";
pub const TEXT_IMPORT_MISSING: &str = "Not found; the agent skips it";
pub const TEXT_IMPORT_OUTSIDE: &str = "Outside the agent's folders; open it from the file tree";
pub const TEXT_IMPORT_REPEAT: &str = "Already imported";
pub const TEXT_OTHER_READ_ONLY: &str =
    "Read-only. Peroun shows these files; each agent reads them itself.";
pub const TEXT_OTHER_UNDOCUMENTED: &str = "This agent does not document its configuration files";
pub const TEXT_OTHER_UNKNOWN: &str = "Peroun does not know this agent's files yet";
pub const TEXT_NOT_TEXT: &str = "This file is not text";
pub const TEXT_KEY_NOT_STORED: &str =
    "The key could not be stored in the system keychain; nothing changed";
/// `{name}` is the profile's name.
pub const TEXT_KEY_IN_BOTH: &str =
    "The profile `{name}` holds the key; the settings file still holds it too";
/// `{name}` is the profile's name.
pub const TEXT_KEY_WARNING: &str = "Sessions that use your own settings no longer get this key; \
                                    start them with the profile `{name}` instead.";
/// `{event}` is the hook's event.
pub const TEXT_NO_SAMPLE: &str = "This session has nothing to sample for `{event}` yet";
pub const TEXT_SAMPLE_PATTERN: &str = "This matcher is a pattern; the newest call was taken";
pub const TEXT_SAMPLE_TOO_LARGE: &str = "This sample is too large to run; edit it";
pub const TEXT_SHELL_REFUSED: &str = "This system's agent does not run this hook's `shell`";
pub const TEXT_IMPORT_BUDGET: &str = "Imports past 16 MiB were listed, not read";
/// `{count}` is how many backups still hold the key.
pub const TEXT_KEY_BACKUPS_LEFT: &str =
    "{count} backups of this file still hold the key; delete them from Backups";
/// `{name}` is the profile's name.
pub const TEXT_KEY_PROFILE_LEFT: &str = "The key could not be stored in the system keychain, and \
                                         the new profile `{name}` could not be removed; delete it \
                                         in Connection profiles";

pub const TEXT_CONFIRM_CODE_TITLE: &str = "Save a code change?";
pub const TEXT_CONFIRM_CODE: &str = "Save a change the agent acts on at its next start? It can \
                                     make the agent run code or skip permission prompts.";
pub const TEXT_CONFIRM_CODE_BUTTON: &str = "Save";
pub const TEXT_CONFIRM_SECRET_TITLE: &str = "Store this value in clear?";
pub const TEXT_CONFIRM_SECRET: &str = "This looks like a secret. It will be stored in clear in \
                                       the agent's settings file and given to every session. A \
                                       connection profile keeps it in the system keychain \
                                       instead.";
pub const TEXT_CONFIRM_SECRET_BUTTON: &str = "Save anyway";
pub const TEXT_CONFIRM_RUN_TITLE: &str = "Test-run this hook?";
pub const TEXT_CONFIRM_RUN: &str = "Run this hook command now? It runs as you with the sample \
                                    input, starting in an empty scratch folder, for at most 60 \
                                    seconds, without Peroun's keys or connection settings. This \
                                    is not a sandbox: the command can read and change your files.";
pub const TEXT_CONFIRM_RUN_BUTTON: &str = "Run";

/// The word for each category in a notice's list.
pub const CATEGORY_WORDS: &[(Category, &str)] = &[
    (Category::Permissions, "permissions"),
    (Category::Environment, "environment"),
    (Category::Model, "model"),
    (Category::StatusLine, "status line"),
    (Category::OutputStyle, "output style"),
    (Category::Hooks, "hooks"),
    (Category::Other, "other settings"),
    (Category::Instructions, "instructions"),
    (Category::Memory, "memory"),
    (Category::Agents, "agents"),
    (Category::Commands, "commands"),
    (Category::Skills, "skills"),
    (Category::OutputStyles, "output styles"),
    (Category::Keybindings, "keyboard settings"),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigItem {
    pub id: String,
    pub level: Level,
    pub kind: ItemKind,
    pub name: String,
    pub path: String,
    pub description: Option<String>,
    pub problem: Option<String>,
    pub read_only: Option<String>,
    pub shadowed_by: Option<Level>,
    /// The plugin's id, for an item a plugin brings.
    pub plugin: Option<String>,
    /// The item id of the skill or the importing file.
    pub parent: Option<String>,
    /// The `@…` text of an import.
    pub import_spec: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelInfo {
    pub level: Level,
    pub root: Option<String>,
    pub read_only: Option<String>,
    pub items: Vec<ConfigItem>,
    pub truncated: u32,
    pub unreadable: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Masked {
    Plain {
        value: Value,
    },
    Hidden,
    /// A string with its secret-looking words masked.
    Partly {
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingRow {
    pub path: String,
    pub level: Level,
    pub value: Masked,
    pub overridden: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub level: Level,
    pub item_id: Option<String>,
    pub base_hash: Option<String>,
    pub rows: Vec<SettingRow>,
    pub problem: Option<String>,
    pub secret: bool,
}

/// Ids are `<settings item id>/<key>`, or `<settings item id>/off-<key>` for a hook turned off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HookRow {
    pub id: String,
    pub level: Level,
    pub event: String,
    pub matcher: Option<String>,
    #[serde(rename = "type")]
    pub kind: String,
    /// Masked word by word.
    pub command: String,
    pub command_hidden: bool,
    pub timeout: Option<u32>,
    pub on: bool,
    pub editable: bool,
    pub runnable: bool,
    pub plugin: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandLine {
    pub model: Option<String>,
    pub mode: Option<String>,
    pub profile: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigOverview {
    pub folder: Option<String>,
    pub levels: Vec<LevelInfo>,
    pub settings: Vec<SettingsView>,
    pub effective: Vec<SettingRow>,
    pub hooks: Vec<HookRow>,
    /// Every level whose file sets `disableAllHooks: true`.
    pub all_hooks_off: Vec<Level>,
    pub provenance: Option<String>,
    pub status: Option<String>,
    pub command_line: Option<CommandLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigTarget {
    pub level: Level,
    pub folder: Option<String>,
}

/// No value may hold the mask; at a masked path only `Remove`, `RemoveAt`, `Move` and
/// `ReplaceHidden` apply.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum SettingsEdit {
    Set {
        path: Vec<String>,
        value: Value,
    },
    Remove {
        path: Vec<String>,
    },
    Insert {
        path: Vec<String>,
        index: usize,
        value: Value,
    },
    RemoveAt {
        path: Vec<String>,
        index: usize,
    },
    Move {
        path: Vec<String>,
        from: usize,
        to: usize,
    },
    ReplaceHidden {
        path: Vec<String>,
        value: String,
    },
}

// Values may be secrets, so only their kind and size print.
impl std::fmt::Debug for SettingsEdit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Set { path, value } => f
                .debug_struct("Set")
                .field("path", path)
                .field("value", &ValueShape(value))
                .finish(),
            Self::Remove { path } => f.debug_struct("Remove").field("path", path).finish(),
            Self::Insert { path, index, value } => f
                .debug_struct("Insert")
                .field("path", path)
                .field("index", index)
                .field("value", &ValueShape(value))
                .finish(),
            Self::RemoveAt { path, index } => f
                .debug_struct("RemoveAt")
                .field("path", path)
                .field("index", index)
                .finish(),
            Self::Move { path, from, to } => f
                .debug_struct("Move")
                .field("path", path)
                .field("from", from)
                .field("to", to)
                .finish(),
            Self::ReplaceHidden { path, value } => f
                .debug_struct("ReplaceHidden")
                .field("path", path)
                .field("value_chars", &value.chars().count())
                .finish(),
        }
    }
}

struct ValueShape<'a>(&'a Value);

impl std::fmt::Debug for ValueShape<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            Value::Null => f.write_str("null"),
            Value::Bool(_) => f.write_str("bool"),
            Value::Number(_) => f.write_str("number"),
            Value::String(s) => write!(f, "string({} chars)", s.chars().count()),
            Value::Array(a) => write!(f, "array({} items)", a.len()),
            Value::Object(o) => write!(f, "object({} keys)", o.len()),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reach {
    pub sessions: u32,
    pub restart: u32,
    pub categories: Vec<String>,
}

/// `preview_id` is `None` when there are problems, or for an editor check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub preview_id: Option<String>,
    pub label: String,
    pub path: String,
    pub diff: FileDiff,
    pub problems: Vec<Problem>,
    pub warnings: Vec<String>,
    /// Each code change as `<place>: <text masked word by word>`.
    pub commands: Vec<String>,
    pub reach: Reach,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ConfigSaved {
    Saved {
        item_id: String,
        /// A key move's warning.
        warning: Option<String>,
    },
    Conflict,
    Cancelled,
    Invalid {
        problems: Vec<Problem>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub id: String,
    pub ms: u64,
    pub bytes: u64,
}

/// `command` `None` keeps the hook's command as the file holds it.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HookInput {
    pub event: String,
    pub matcher: Option<String>,
    pub command: Option<String>,
    pub timeout: Option<u32>,
}

impl std::fmt::Debug for HookInput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HookInput")
            .field("event", &self.event)
            .field("matcher", &self.matcher)
            .field(
                "command_chars",
                &self.command.as_ref().map(|c| c.chars().count()),
            )
            .field("timeout", &self.timeout)
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RunOutcome {
    Continues,
    Context,
    Blocks,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HookRun {
    pub code: Option<i32>,
    pub timed_out: bool,
    pub ms: u64,
    pub stdout: String,
    pub stderr: String,
    pub stdout_cut: u64,
    pub stderr_cut: u64,
    pub outcome: RunOutcome,
    pub decision: Option<String>,
    /// An output was still held open after the exit; reading stopped.
    pub still_open: bool,
    /// The shell's short label.
    pub shell: Option<String>,
}

/// One source the agent's merge read, as the sidecar answers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigTier {
    pub source: String,
    pub path: Option<String>,
    pub keys: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Effective {
    pub model: Option<String>,
    pub env_model: Option<String>,
    pub default_mode: Option<String>,
    pub output_style: Option<String>,
    pub disable_all_hooks: bool,
    pub managed_hooks_only: bool,
    pub managed_rules_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigProvenance {
    pub tiers: Vec<ConfigTier>,
    pub effective: Effective,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PluginItems {
    pub items: Vec<ConfigItem>,
    pub hooks: Vec<HookRow>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletedFile {
    pub id: String,
    pub level: Level,
    pub kind: ItemKind,
    pub label: String,
    pub path: String,
    pub backups: Vec<Backup>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SampleSession {
    pub key: String,
    pub label: String,
}

/// `note` is the pattern line, when the matcher was a pattern.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSample {
    pub sample: String,
    pub note: Option<String>,
}

// The sample carries a session's values unmasked, so only its size prints.
impl std::fmt::Debug for SessionSample {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionSample")
            .field("sample_bytes", &self.sample.len())
            .field("note", &self.note)
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OtherLevel {
    System,
    User,
    Project,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtherFile {
    pub id: String,
    pub level: OtherLevel,
    pub label: String,
    pub path: String,
    pub exists: bool,
    pub bytes: Option<u64>,
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtherAgent {
    pub id: String,
    pub installed: bool,
    pub files: Vec<OtherFile>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtherAgents {
    pub agents: Vec<OtherAgent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtherText {
    pub text: String,
    pub masked: usize,
    pub cut: bool,
}

/// What the configuration commands share for the app's run.
pub struct ConfigState {
    pub ids: ids::ConfigIds,
    pub previews: previews::Previews,
    /// One config write at a time.
    pub writer: Mutex<()>,
    /// One test-run at a time.
    pub running: Mutex<()>,
    pub off: off::OffRecords,
    pub backups: backups::Backups,
    pub rulings: rulings::Rulings,
    pub watch: watch::Watch,
    pub other_ids: others::OtherIds,
    pub plugin_files: plugin_items::PluginFiles,
}

impl ConfigState {
    pub fn new(backups_dir: PathBuf, records: PathBuf) -> ConfigState {
        ConfigState {
            ids: ids::ConfigIds::default(),
            previews: previews::Previews::default(),
            writer: Mutex::new(()),
            running: Mutex::new(()),
            off: off::OffRecords::open(records),
            backups: backups::Backups::new(backups_dir),
            rulings: rulings::Rulings::default(),
            watch: watch::Watch::new(),
            other_ids: others::OtherIds::default(),
            plugin_files: plugin_items::PluginFiles::default(),
        }
    }
}

/// A config path as the core knows it: canonical, with its level, kind and project folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigEntry {
    pub path: PathBuf,
    pub level: Level,
    pub kind: ItemKind,
    pub folder: Option<PathBuf>,
}

/// What a config write changed, for the notices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub level: Level,
    pub folder: Option<PathBuf>,
    pub kind: ItemKind,
    pub categories: Vec<Category>,
}

/// A code change as the native dialog shows it, in full; nothing else shows its text.
#[derive(Clone, PartialEq, Eq)]
pub struct CodeChange {
    pub place: String,
    pub text: String,
}

impl std::fmt::Debug for CodeChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CodeChange")
            .field("place", &self.place)
            .field("text_chars", &self.text.chars().count())
            .finish()
    }
}

/// The owner's answers to the native questions; only the dialog's return value grants.
pub trait Consent: Send + Sync {
    fn confirm_code(&self, changes: &[CodeChange]) -> bool;
    fn confirm_secret(&self, names: &[String]) -> bool;
    fn confirm_run(&self, command: &str, shell: &str) -> bool;
}

/// What a config write needs, taken as arguments so it runs without the app.
pub struct ConfigDeps<'a> {
    pub env: &'a Env,
    pub known: &'a [PathBuf],
    pub state: &'a ConfigState,
    pub viewer: &'a ViewerState,
    pub consent: &'a dyn Consent,
    pub live: &'a [LiveSession],
    pub announce: &'a dyn Fn(&Written),
    pub now_ms: u64,
    pub keys: &'a dyn KeyStore,
}

/// Where a moved key goes: a connection profile and its keychain entry.
pub trait KeyStore: Send + Sync {
    fn save_key(&self, profile: Profile, secret: &str) -> Result<(), String>;
    fn read_key(&self, profile_id: &str) -> Result<Option<String>, String>;
    fn forget(&self, profile_id: &str) -> Result<(), String>;
}

const NOT_AVAILABLE_KEYS: &str = "Not available";

/// Refuses every call, for a run without the profile store.
pub struct NoKeys;

impl KeyStore for NoKeys {
    fn save_key(&self, _profile: Profile, _secret: &str) -> Result<(), String> {
        Err(NOT_AVAILABLE_KEYS.to_string())
    }
    fn read_key(&self, _profile_id: &str) -> Result<Option<String>, String> {
        Err(NOT_AVAILABLE_KEYS.to_string())
    }
    fn forget(&self, _profile_id: &str) -> Result<(), String> {
        Err(NOT_AVAILABLE_KEYS.to_string())
    }
}

/// The app's profiles, their keys in the keychain handle the store writes through.
pub struct ProfileKeys<'a> {
    pub profiles: &'a ProfileStore,
}

impl KeyStore for ProfileKeys<'_> {
    fn save_key(&self, profile: Profile, secret: &str) -> Result<(), String> {
        self.profiles.save(profile, Some(secret.to_string()))
    }
    fn read_key(&self, profile_id: &str) -> Result<Option<String>, String> {
        self.profiles.read_secret(profile_id)
    }
    fn forget(&self, profile_id: &str) -> Result<(), String> {
        self.profiles.delete(profile_id)
    }
}

impl ConfigDeps<'_> {
    /// The roots of the agent's environment; known folders are passed apart.
    pub fn roots(&self) -> peroun_config::Roots {
        peroun_config::locations::roots(self.env, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SECRET: &str = "fake-secret-0000";

    #[test]
    fn settings_edits_never_print_their_values() {
        let path = vec!["env".to_string(), "FAKE_TOKEN".to_string()];
        let edits = [
            SettingsEdit::Set {
                path: path.clone(),
                value: json!(SECRET),
            },
            SettingsEdit::Set {
                path: path.clone(),
                value: json!({ "FAKE_TOKEN": SECRET }),
            },
            SettingsEdit::Insert {
                path: path.clone(),
                index: 0,
                value: json!([SECRET]),
            },
            SettingsEdit::ReplaceHidden {
                path,
                value: SECRET.to_string(),
            },
        ];
        for edit in &edits {
            let shown = format!("{edit:?} {edit:#?}");
            assert!(!shown.contains(SECRET), "{shown}");
            assert!(!shown.contains("fake-secret"), "{shown}");
        }
        let shown = format!("{:?}", edits[3]);
        assert!(
            shown.contains("FAKE_TOKEN") && shown.contains("16"),
            "{shown}"
        );
    }

    #[test]
    fn hook_inputs_never_print_their_command() {
        let input = HookInput {
            event: "PreToolUse".to_string(),
            matcher: Some("Bash".to_string()),
            command: Some(format!("echo {SECRET}")),
            timeout: Some(5),
        };
        let shown = format!("{input:?} {input:#?}");
        assert!(!shown.contains(SECRET), "{shown}");
        assert!(
            shown.contains("PreToolUse") && shown.contains("Bash"),
            "{shown}"
        );
    }
}
