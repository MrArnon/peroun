use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::custom::{program_refusal, validate_custom};

pub const SETTINGS_FILE: &str = "agents.json";
pub const MAX_SETTINGS_BYTES: u64 = 1_048_576;
pub const MAX_CUSTOM: usize = 32;
pub const MAX_CONSENTED: usize = 256;
pub const MAX_CUSTOM_NAME_CHARS: usize = 100;
pub const MAX_CUSTOM_ARGS: usize = 32;
pub const MAX_CUSTOM_ARG_CHARS: usize = 1_024;
pub const PROGRAM_MISSING: &str = "This program could not be found";

const BAD_FILE: &str = "agents.json.bad";
const RESET: &str = "Agent settings could not be read; they were kept as agents.json.bad and reset";
const NOT_SAVED: &str =
    "Agent settings were not saved: agents.json could not be read and is kept as it is";
const TOO_MANY: &str = "Too many agent programs are allowed; forget one in Settings → Agents";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomAgent {
    pub id: String,
    pub name: String,
    pub program: PathBuf,
    pub args: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSettings {
    pub chosen: BTreeMap<String, PathBuf>,
    pub custom: Vec<CustomAgent>,
    /// Ids handed out so far; the next is `custom-<n + 1>`.
    #[serde(default)]
    pub next_custom: u32,
    pub consented: BTreeSet<PathBuf>,
}

impl AgentSettings {
    /// The settings and a notice for the user when the file could not be read.
    pub fn load(folder: &Path) -> Result<(AgentSettings, Option<String>), String> {
        let file = folder.join(SETTINGS_FILE);
        let bytes = match read_capped(&file) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return Ok((AgentSettings::default(), None));
            }
            Err(e) => return Err(format!("Agent settings could not be read: {e}")),
        };
        match parse(&bytes) {
            Some(settings) => Ok((settings, None)),
            None => {
                fs::rename(&file, folder.join(BAD_FILE))
                    .map_err(|e| format!("Agent settings could not be read: {e}"))?;
                Ok((AgentSettings::default(), Some(RESET.to_string())))
            }
        }
    }

    pub fn save(&self, folder: &Path) -> Result<(), String> {
        let failed = |e: std::io::Error| format!("Agent settings could not be saved: {e}");
        // A file this run could not read, or could not move aside, is never replaced.
        match read_capped(&folder.join(SETTINGS_FILE)) {
            Ok(bytes) if parse(&bytes).is_none() => return Err(NOT_SAVED.to_string()),
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(failed(e)),
            _ => {}
        }
        let mut text = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        text.push(b'\n');
        fs::create_dir_all(folder).map_err(failed)?;
        // Dropped before it is persisted, the temporary file removes itself.
        let mut temp = tempfile::NamedTempFile::new_in(folder).map_err(failed)?;
        temp.write_all(&text).map_err(failed)?;
        temp.as_file().sync_all().map_err(failed)?;
        temp.persist(folder.join(SETTINGS_FILE))
            .map_err(|e| failed(e.error))?;
        Ok(())
    }

    /// A program that does not exist is never consented.
    pub fn is_consented(&self, program: &Path) -> bool {
        canonical(program).is_some_and(|path| self.consented.contains(&path))
    }

    pub fn consent(&mut self, program: &Path) -> Result<(), String> {
        let path = canonical(program).ok_or_else(|| PROGRAM_MISSING.to_string())?;
        if self.consented.contains(&path) {
            return Ok(());
        }
        if self.consented.len() >= MAX_CONSENTED {
            return Err(TOO_MANY.to_string());
        }
        self.consented.insert(path);
        Ok(())
    }

    pub fn forget(&mut self, program: &Path) {
        let path = canonical(program).unwrap_or_else(|| program.to_path_buf());
        self.consented.remove(&path);
    }
}

/// The path consent compares, in plain form (no `\\?\` on Windows where one exists).
pub fn canonical(program: &Path) -> Option<PathBuf> {
    dunce::canonicalize(program).ok()
}

fn read_capped(file: &Path) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(file)?
        .take(MAX_SETTINGS_BYTES + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn parse(bytes: &[u8]) -> Option<AgentSettings> {
    if u64::try_from(bytes.len()).ok()? > MAX_SETTINGS_BYTES {
        return None;
    }
    let mut settings: AgentSettings = serde_json::from_slice(bytes).ok()?;
    if settings.custom.len() > MAX_CUSTOM || settings.consented.len() > MAX_CONSENTED {
        return None;
    }
    // An edited file is held to what the dialogs accept, so they show exactly what runs.
    let entries_ok = settings.custom.iter().enumerate().all(|(at, c)| {
        custom_number(&c.id).is_some()
            && !settings.custom[..at].iter().any(|other| other.id == c.id)
            && validate_custom(&c.name, &c.args).is_ok()
            && program_refusal(&c.program).is_none()
    }) && settings
        .chosen
        .values()
        .all(|p| program_refusal(p).is_none());
    if !entries_ok {
        return None;
    }
    // An edited file must not make the counter hand out an id already in use.
    let highest = settings
        .custom
        .iter()
        .filter_map(|c| custom_number(&c.id))
        .max()
        .unwrap_or(0);
    settings.next_custom = settings.next_custom.max(highest);
    Some(settings)
}

fn custom_number(id: &str) -> Option<u32> {
    let digits = id.strip_prefix("custom-")?;
    if digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}
