use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use peroun_secrets::SecretStore;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub const INHERIT_ID: &str = "inherit";
pub const INHERIT_NAME: &str = "Use my settings";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ProfileKind {
    Inherit,
    AnthropicApiKey,
    Bedrock {
        region: String,
        aws_profile: Option<String>,
    },
    Vertex {
        project_id: String,
        region: String,
    },
    Gateway {
        base_url: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Models {
    pub opus: Option<String>,
    pub sonnet: Option<String>,
    pub haiku: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub kind: ProfileKind,
    #[serde(default)]
    pub models: Option<Models>,
    #[serde(default)]
    pub has_secret: bool,
}

impl Profile {
    pub fn inherit() -> Profile {
        Profile {
            id: INHERIT_ID.to_string(),
            name: INHERIT_NAME.to_string(),
            kind: ProfileKind::Inherit,
            models: None,
            has_secret: false,
        }
    }
}

fn needs_secret(kind: &ProfileKind) -> bool {
    matches!(
        kind,
        ProfileKind::AnthropicApiKey | ProfileKind::Gateway { .. }
    )
}

/// The `--settings` JSON for a profile; `None` leaves the user's own settings untouched.
pub fn settings_for(profile: &Profile, key_helper: &Path) -> Option<Value> {
    let helper = format!("\"{}\" {}", key_helper.display(), profile.id);
    let mut env = Map::new();
    let mut with_helper = false;
    match &profile.kind {
        ProfileKind::Inherit => return None,
        ProfileKind::AnthropicApiKey => {
            env.insert(
                "ANTHROPIC_BASE_URL".into(),
                json!("https://api.anthropic.com"),
            );
            with_helper = true;
        }
        ProfileKind::Gateway { base_url } => {
            env.insert("ANTHROPIC_BASE_URL".into(), json!(base_url));
            with_helper = true;
        }
        ProfileKind::Bedrock {
            region,
            aws_profile,
        } => {
            env.insert("CLAUDE_CODE_USE_BEDROCK".into(), json!("1"));
            env.insert("AWS_REGION".into(), json!(region));
            if let Some(p) = aws_profile {
                env.insert("AWS_PROFILE".into(), json!(p));
            }
        }
        ProfileKind::Vertex { project_id, region } => {
            env.insert("CLAUDE_CODE_USE_VERTEX".into(), json!("1"));
            env.insert("CLOUD_ML_REGION".into(), json!(region));
            env.insert("ANTHROPIC_VERTEX_PROJECT_ID".into(), json!(project_id));
        }
    }
    if let Some(m) = &profile.models {
        for (key, value) in [
            ("ANTHROPIC_DEFAULT_OPUS_MODEL", &m.opus),
            ("ANTHROPIC_DEFAULT_SONNET_MODEL", &m.sonnet),
            ("ANTHROPIC_DEFAULT_HAIKU_MODEL", &m.haiku),
        ] {
            if let Some(v) = value {
                env.insert(key.into(), json!(v));
            }
        }
    }
    let mut settings = Map::new();
    settings.insert("env".into(), Value::Object(env));
    if with_helper {
        settings.insert("apiKeyHelper".into(), json!(helper));
    }
    Some(Value::Object(settings))
}

/// Dev location of the key helper: next to the app executable. A bundled build supplies its own.
pub fn key_helper_path() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("cannot locate the app directory")?;
    Ok(dir.join(format!("peroun-key{}", std::env::consts::EXE_SUFFIX)))
}

pub struct ProfileStore {
    path: PathBuf,
    secrets: Box<dyn SecretStore + Send + Sync>,
    lock: Mutex<()>,
}

impl ProfileStore {
    pub fn new(path: &Path, secrets: Box<dyn SecretStore + Send + Sync>) -> ProfileStore {
        ProfileStore {
            path: path.to_path_buf(),
            secrets,
            lock: Mutex::new(()),
        }
    }

    fn guard(&self) -> std::sync::MutexGuard<'_, ()> {
        self.lock
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn read(&self) -> Result<Vec<Profile>, String> {
        let text = match fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("Cannot read profiles: {e}")),
        };
        let mut profiles: Vec<Profile> =
            serde_json::from_str(&text).map_err(|e| format!("Cannot parse profiles: {e}"))?;
        profiles.retain(|p| p.id != INHERIT_ID);
        Ok(profiles)
    }

    fn write(&self, profiles: &[Profile]) -> Result<(), String> {
        let stored: Vec<Profile> = profiles
            .iter()
            .map(|p| Profile {
                has_secret: false,
                ..p.clone()
            })
            .collect();
        let text = serde_json::to_string_pretty(&stored).map_err(|e| e.to_string())?;
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = self.path.with_extension("json.tmp");
        write_private(&tmp, text.as_bytes()).map_err(|e| format!("Cannot save profiles: {e}"))?;
        fs::rename(&tmp, &self.path).map_err(|e| format!("Cannot save profiles: {e}"))
    }

    fn with_secret_flag(&self, mut p: Profile) -> Result<Profile, String> {
        p.has_secret = needs_secret(&p.kind) && self.secrets.get(&p.id)?.is_some();
        Ok(p)
    }

    pub fn list(&self) -> Result<Vec<Profile>, String> {
        let _g = self.guard();
        let mut out = vec![Profile::inherit()];
        for p in self.read()? {
            out.push(self.with_secret_flag(p)?);
        }
        Ok(out)
    }

    pub fn save(&self, p: Profile, secret: Option<String>) -> Result<(), String> {
        let _g = self.guard();
        if p.id == INHERIT_ID {
            return Err("The default profile cannot be changed".to_string());
        }
        if p.id.trim().is_empty() || p.name.trim().is_empty() {
            return Err("A profile needs an id and a name".to_string());
        }
        match secret.filter(|s| !s.is_empty()) {
            Some(s) if needs_secret(&p.kind) => self.secrets.set(&p.id, &s)?,
            _ if !needs_secret(&p.kind) => self.secrets.delete(&p.id)?,
            _ => {}
        }
        let mut all = self.read()?;
        match all.iter_mut().find(|x| x.id == p.id) {
            Some(slot) => *slot = p,
            None => all.push(p),
        }
        self.write(&all)
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        let _g = self.guard();
        if id == INHERIT_ID {
            return Err("The default profile cannot be deleted".to_string());
        }
        let mut all = self.read()?;
        all.retain(|p| p.id != id);
        self.write(&all)?;
        self.secrets.delete(id)
    }

    fn find(&self, id: &str) -> Result<Profile, String> {
        if id == INHERIT_ID {
            return Ok(Profile::inherit());
        }
        self.read()?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| "Unknown profile".to_string())
    }

    pub fn require_secret(&self, id: &str) -> Result<(), String> {
        let _g = self.guard();
        let p = self.find(id)?;
        if needs_secret(&p.kind) && self.secrets.get(&p.id)?.is_none() {
            return Err(format!("Profile {} has no key saved", p.name));
        }
        Ok(())
    }

    /// Checks the profile can start and returns the settings the agent is launched with.
    pub fn settings_for_start(&self, id: &str, key_helper: &Path) -> Result<Option<Value>, String> {
        self.require_secret(id)?;
        let _g = self.guard();
        Ok(settings_for(&self.find(id)?, key_helper))
    }
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut file = opts.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use peroun_secrets::MemoryStore;

    fn store(dir: &Path) -> ProfileStore {
        ProfileStore::new(&dir.join("p.json"), Box::new(MemoryStore::new()))
    }

    fn gateway(id: &str) -> Profile {
        Profile {
            id: id.into(),
            name: "Gw".into(),
            kind: ProfileKind::Gateway {
                base_url: "https://g.example.test".into(),
            },
            models: None,
            has_secret: false,
        }
    }

    #[test]
    fn serde_shape_is_tagged_camel_case() {
        let p = Profile {
            kind: ProfileKind::Bedrock {
                region: "r".into(),
                aws_profile: None,
            },
            ..gateway("b")
        };
        let v = serde_json::to_value(&p).unwrap();
        assert_eq!(v["kind"]["type"], "bedrock");
        assert_eq!(v["kind"]["awsProfile"], Value::Null);
        assert_eq!(v["hasSecret"], false);
    }

    #[test]
    fn list_reports_secret_flag_and_delete_removes_secret() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        s.save(gateway("g"), Some("k".into())).unwrap();
        assert!(s.list().unwrap()[1].has_secret);
        s.delete("g").unwrap();
        assert_eq!(s.list().unwrap().len(), 1);
        assert!(s.require_secret("g").is_err());
    }

    #[test]
    fn save_without_secret_keeps_the_stored_one_and_updates_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        s.save(gateway("g"), Some("k".into())).unwrap();
        let mut renamed = gateway("g");
        renamed.name = "Renamed".into();
        s.save(renamed, None).unwrap();
        let list = s.list().unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[1].name, "Renamed");
        assert!(list[1].has_secret);
    }

    #[test]
    fn invalid_saves_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        assert!(s.save(Profile::inherit(), None).is_err());
        let mut blank = gateway("g");
        blank.name = " ".into();
        assert!(s.save(blank, None).is_err());
    }

    #[test]
    fn start_settings_need_the_key() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        s.save(gateway("g"), None).unwrap();
        let helper = Path::new("/h/peroun-key");
        assert!(s.settings_for_start("g", helper).is_err());
        assert_eq!(s.settings_for_start("inherit", helper).unwrap(), None);
        assert!(s.settings_for_start("nope", helper).is_err());
        s.save(gateway("g"), Some("k".into())).unwrap();
        let settings = s.settings_for_start("g", helper).unwrap().unwrap();
        assert_eq!(settings["apiKeyHelper"], "\"/h/peroun-key\" g");
    }

    #[test]
    fn corrupt_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("p.json"), "{").unwrap();
        assert!(store(dir.path()).list().is_err());
    }

    #[test]
    fn helper_path_names_the_binary() {
        let p = key_helper_path().unwrap();
        assert!(
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("peroun-key")
        );
    }
}
