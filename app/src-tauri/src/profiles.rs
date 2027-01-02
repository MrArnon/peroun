use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use peroun_secrets::{SecretStore, is_profile_key_id, valid_profile_id};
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
    /// The agent's own account, signed in with its own folder.
    Account {
        sign_in: AccountSignIn,
    },
    /// Another agent's own account, in a folder of its own; never the default agent's.
    AgentAccount {
        agent: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AccountSignIn {
    Subscription,
    Organization,
}

const ACCOUNTS_DIR: &str = "accounts";
const TEXT_FOLDER_REFUSED: &str = "This connection's folder is a link or not Peroun's own";
pub(crate) const TEXT_OTHER_AGENT: &str = "This connection is for another agent";
const TEXT_NO_KIND: &str = "This agent has no account connection on this system";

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,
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
            default_model: None,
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

fn check_id(id: &str) -> Result<(), String> {
    if id == INHERIT_ID || is_profile_key_id(id) {
        Ok(())
    } else if valid_profile_id(id) {
        Err("A profile id cannot start with \"mcp-\"".to_string())
    } else {
        Err("A profile id may only use letters, digits, '-' and '_' (at most 64)".to_string())
    }
}

pub(crate) fn check_base_url(raw: &str) -> Result<(), String> {
    let bad = || {
        "The gateway URL must be https:// (http only for localhost) with no credentials, query or fragment".to_string()
    };
    let url = url::Url::parse(raw).map_err(|_| bad())?;
    let host_ok = match url.host() {
        Some(url::Host::Domain(d)) => d == "localhost" || url.scheme() == "https",
        Some(url::Host::Ipv4(ip)) => url.scheme() == "https" || ip.octets() == [127, 0, 0, 1],
        Some(url::Host::Ipv6(ip)) => url.scheme() == "https" || ip == std::net::Ipv6Addr::LOCALHOST,
        None => false,
    };
    let scheme_ok = matches!(url.scheme(), "https" | "http");
    let plain = url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none();
    if scheme_ok && host_ok && plain {
        Ok(())
    } else {
        Err(bad())
    }
}

pub(crate) fn valid_model_id(model: &str) -> bool {
    !model.is_empty()
        && model.chars().count() <= 200
        && !model.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn check_model(model: &str) -> Result<(), String> {
    if valid_model_id(model) {
        Ok(())
    } else {
        Err("The default model must be a model id with no spaces".to_string())
    }
}

#[cfg(windows)]
const UNSAFE_HELPER_CHARS: &str = "\"$`!%^&";
#[cfg(not(windows))]
const UNSAFE_HELPER_CHARS: &str = "\"\\$`";

fn helper_error(path: &Path) -> String {
    format!(
        "Peroun's key helper is in a folder whose name the agent cannot run safely: {}",
        path.display()
    )
}

/// The canonical helper path, or an error when a shell could misread it.
fn safe_helper(path: &Path) -> Result<PathBuf, String> {
    let canonical = fs::canonicalize(path)
        .ok()
        .filter(|p| p.is_file())
        .ok_or_else(|| {
            format!(
                "Key helper not found at {}; build it with: cargo build -p peroun-secrets",
                path.display()
            )
        })?;
    #[cfg(windows)]
    let canonical = {
        let text = canonical.to_string_lossy();
        match text.strip_prefix(r"\\?\UNC\") {
            Some(rest) => PathBuf::from(format!(r"\\{rest}")),
            None => text
                .strip_prefix(r"\\?\")
                .map_or(canonical.clone(), PathBuf::from),
        }
    };
    let text = canonical.to_string_lossy();
    let bad = text
        .chars()
        .any(|c| c.is_control() || UNSAFE_HELPER_CHARS.contains(c));
    if bad || text.contains('\u{fffd}') {
        return Err(helper_error(&canonical));
    }
    Ok(canonical)
}

/// The `--settings` JSON for a profile; `None` leaves the user's own settings untouched.
pub fn settings_for(profile: &Profile, key_helper: &Path) -> Option<Value> {
    debug_assert!(check_id(&profile.id).is_ok());
    let helper = format!("\"{}\" {}", key_helper.display(), profile.id);
    let mut env = Map::new();
    let mut with_helper = false;
    match &profile.kind {
        ProfileKind::Inherit | ProfileKind::AgentAccount { .. } => return None,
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
        ProfileKind::Account { .. } => {}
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
    let default_model = profile.default_model.as_deref().filter(|m| !m.is_empty());
    if let Some(model) = default_model {
        // An ANTHROPIC_MODEL in the user's settings files would outrank the `model` setting.
        env.insert("ANTHROPIC_MODEL".into(), json!(model));
    }
    let mut settings = Map::new();
    settings.insert("env".into(), Value::Object(env));
    if let Some(model) = default_model {
        settings.insert("model".into(), json!(model));
    }
    if with_helper {
        settings.insert("apiKeyHelper".into(), json!(helper));
    }
    Some(Value::Object(settings))
}

/// Credential sources a profile replaces, as the agent CLI reads them.
pub(crate) const CREDENTIAL_ENV: [&str; 32] = [
    "ANTHROPIC_API_KEY",
    "ANTHROPIC_AUTH_TOKEN",
    "ANTHROPIC_CUSTOM_HEADERS",
    "ANTHROPIC_FOUNDRY_API_KEY",
    "ANTHROPIC_FOUNDRY_AUTH_TOKEN",
    "ANTHROPIC_AWS_API_KEY",
    "AWS_BEARER_TOKEN_BEDROCK",
    "ANTHROPIC_IDENTITY_TOKEN",
    "ANTHROPIC_IDENTITY_TOKEN_FILE",
    "ANTHROPIC_FEDERATION_RULE_ID",
    "ANTHROPIC_ORGANIZATION_ID",
    "ANTHROPIC_WORKSPACE_ID",
    "ANTHROPIC_SERVICE_ACCOUNT_ID",
    "ANTHROPIC_SCOPE",
    "ANTHROPIC_PROFILE",
    "CLAUDE_CODE_OAUTH_TOKEN",
    "CLAUDE_CODE_OAUTH_REFRESH_TOKEN",
    "CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR",
    "CLAUDE_CODE_SESSIONS_OAUTH_TOKEN",
    "CLAUDE_CODE_SESSION_ACCESS_TOKEN",
    "CLAUDE_CODE_SESSION_IDENTITY_TOKEN",
    "CLAUDE_CODE_API_KEY_FILE_DESCRIPTOR",
    "CLAUDE_CODE_GATEWAY_TOKEN_FILE_DESCRIPTOR",
    "CLAUDE_CODE_WEBSOCKET_AUTH_FILE_DESCRIPTOR",
    "CLAUDE_CODE_HFI_BEARER_TOKEN",
    "CLAUDE_CODE_HOST_CREDS_FILE",
    "CLAUDE_CODE_HOST_GATEWAY_KEY_HELPER",
    "CLAUDE_CODE_HOST_AUTH_ENV_VAR",
    "CLAUDE_CODE_CLIENT_CERT",
    "CLAUDE_CODE_CLIENT_KEY",
    "CLAUDE_CODE_CLIENT_KEY_PASSPHRASE",
    "CLAUDE_CODE_MARL_SORREL",
];

pub(crate) const PROVIDER_SWITCHES: [&str; 9] = [
    "CLAUDE_CODE_USE_BEDROCK",
    "CLAUDE_CODE_USE_VERTEX",
    "CLAUDE_CODE_USE_FOUNDRY",
    "CLAUDE_CODE_USE_ANTHROPIC_AWS",
    "CLAUDE_CODE_USE_ANTHROPIC_GOOGLE_CLOUD",
    "CLAUDE_CODE_USE_MANTLE",
    "CLAUDE_CODE_USE_GATEWAY",
    "CLAUDE_CODE_USE_GATEWAY_AUTH",
    "CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST",
];

/// Endpoints that route model traffic around the profile's own.
pub(crate) const ENDPOINT_ENV: [&str; 10] = [
    "_CLAUDE_CODE_ASSUME_FIRST_PARTY_BASE_URL",
    "CLAUDE_CODE_HOST_GATEWAY",
    "ANTHROPIC_UNIX_SOCKET",
    "CLAUDE_CODE_RUNNER_MODEL_SOCKET",
    "ANTHROPIC_BEDROCK_BASE_URL",
    "ANTHROPIC_VERTEX_BASE_URL",
    "ANTHROPIC_FOUNDRY_BASE_URL",
    "ANTHROPIC_AWS_BASE_URL",
    "ANTHROPIC_GOOGLE_CLOUD_BASE_URL",
    "ANTHROPIC_BEDROCK_MANTLE_BASE_URL",
];

const CREDENTIAL_SETTINGS: [&str; 1] = ["customHeadersHelper"];

/// Keeps a profile's session to its own endpoint: no update checks, error reports or other
/// calls the CLI would make to its vendor's services.
const QUIET_ENV: (&str, &str) = ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1");

const BEDROCK_KEEP: [&str; 2] = [
    "ANTHROPIC_BEDROCK_",
    "ANTHROPIC_SMALL_FAST_MODEL_AWS_REGION",
];
const VERTEX_KEEP: [&str; 1] = ["ANTHROPIC_VERTEX_"];

/// Prefixes a cloud profile keeps from Peroun's environment, unless the settings blank the
/// name: the kind's own endpoint and region variables. Read from the provider switch the
/// profile turns on, which `isolate` blanks for every other kind.
pub fn keep_env(settings: &Value) -> Vec<&'static str> {
    let on = |name: &str| settings["env"][name] == "1";
    if on("CLAUDE_CODE_USE_BEDROCK") {
        BEDROCK_KEEP.to_vec()
    } else if on("CLAUDE_CODE_USE_VERTEX") {
        VERTEX_KEEP.to_vec()
    } else {
        Vec::new()
    }
}

/// The isolation policy for every non-Inherit profile: each listed name the profile does not
/// set itself, and that is not the kind's own mechanism, is blanked. Empty values win over
/// the user's settings files, and the sidecar drops every blanked name from the agent's
/// environment. `ANTHROPIC_BASE_URL` and `apiKeyHelper` are set by the key-helper kinds and
/// left alone for the cloud kinds, which do not read them.
fn isolate(kind: &ProfileKind, settings: &mut Map<String, Value>) {
    let own: &[&str] = match kind {
        ProfileKind::Bedrock { .. } => &["AWS_BEARER_TOKEN_BEDROCK", "ANTHROPIC_BEDROCK_BASE_URL"],
        ProfileKind::Vertex { .. } => &["ANTHROPIC_VERTEX_BASE_URL"],
        _ => &[],
    };
    if let Some(env) = settings.get_mut("env").and_then(Value::as_object_mut) {
        let names = CREDENTIAL_ENV
            .iter()
            .chain(PROVIDER_SWITCHES.iter())
            .chain(ENDPOINT_ENV.iter());
        for name in names.filter(|n| !own.contains(n)) {
            env.entry(*name).or_insert_with(|| json!(""));
        }
        env.entry(QUIET_ENV.0).or_insert_with(|| json!(QUIET_ENV.1));
    }
    for key in CREDENTIAL_SETTINGS {
        settings.entry(key).or_insert_with(|| json!(""));
    }
}

/// Dev location of the key helper: next to the app executable. A bundled build supplies its own.
pub fn key_helper_path() -> Result<PathBuf, String> {
    helper_path("peroun-key")
}

/// Dev location of the notify helper, found as the key helper is.
pub fn notify_helper_path() -> Result<PathBuf, String> {
    helper_path("peroun-notify")
}

fn helper_path(name: &str) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("cannot locate the app directory")?;
    Ok(dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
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
        Ok(self.read_all()?.0)
    }

    /// The connections and the stored default. The file is a list until a default is stored,
    /// so an older Peroun still reads it.
    fn read_all(&self) -> Result<(Vec<Profile>, Option<String>), String> {
        let text = match fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((Vec::new(), None)),
            Err(e) => return Err(format!("Cannot read profiles: {e}")),
        };
        let parse = |e: serde_json::Error| format!("Cannot parse profiles: {e}");
        let (list, default) = match serde_json::from_str::<Value>(&text).map_err(parse)? {
            Value::Object(mut file) => (
                file.remove("profiles").unwrap_or(Value::Array(Vec::new())),
                file.get("defaultId")
                    .and_then(Value::as_str)
                    .map(String::from),
            ),
            list => (list, None),
        };
        let mut profiles: Vec<Profile> = serde_json::from_value(list).map_err(parse)?;
        profiles.retain(|p| {
            if p.id == INHERIT_ID {
                return false;
            }
            let ok = is_profile_key_id(&p.id);
            if !ok {
                eprintln!("ignoring a stored profile with invalid id {:?}", p.id);
            }
            ok
        });
        Ok((profiles, default))
    }

    fn write(&self, profiles: &[Profile], default: Option<&str>) -> Result<(), String> {
        let stored: Vec<Profile> = profiles
            .iter()
            .map(|p| Profile {
                has_secret: false,
                ..p.clone()
            })
            .collect();
        let file = match default {
            None => json!(stored),
            Some(id) => json!({ "profiles": stored, "defaultId": id }),
        };
        let text = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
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

    /// Each profile's id and name, the default first, read without the keychain.
    pub fn names(&self) -> Result<Vec<(String, String)>, String> {
        let _g = self.guard();
        let inherit = Profile::inherit();
        let mut out = vec![(inherit.id, inherit.name)];
        out.extend(self.read()?.into_iter().map(|p| (p.id, p.name)));
        Ok(out)
    }

    pub fn save(&self, p: Profile, secret: Option<String>) -> Result<(), String> {
        let _g = self.guard();
        if p.id == INHERIT_ID {
            return Err("The default profile cannot be changed".to_string());
        }
        check_id(&p.id)?;
        if p.name.trim().is_empty() {
            return Err("A profile needs a name".to_string());
        }
        if let ProfileKind::Gateway { base_url } = &p.kind {
            check_base_url(base_url)?;
        }
        if let Some(model) = &p.default_model {
            check_model(model)?;
        }
        if let ProfileKind::AgentAccount { agent } = &p.kind {
            let here = peroun_agents::table::row(agent).and_then(|row| {
                peroun_agents::table::account_on(row, crate::agents::agent_account::this_os())
            });
            if here.is_none() {
                return Err(TEXT_NO_KIND.to_string());
            }
        }
        if matches!(
            p.kind,
            ProfileKind::Account { .. } | ProfileKind::AgentAccount { .. }
        ) {
            self.account_folder(&p.id)?;
        }
        let keyed = needs_secret(&p.kind);
        let id = p.id.clone();
        let (mut all, default) = self.read_all()?;
        match all.iter_mut().find(|x| x.id == p.id) {
            Some(slot) => *slot = p,
            None => all.push(p),
        }
        self.write(&all, default.as_deref())?;
        match secret.filter(|s| !s.is_empty()) {
            Some(s) if keyed => self.secrets.set(&id, &s),
            _ if !keyed => self.secrets.delete(&id),
            _ => Ok(()),
        }
    }

    /// The key a profile keeps in the keychain; never sent over IPC or logged.
    pub(crate) fn read_secret(&self, id: &str) -> Result<Option<String>, String> {
        if !is_profile_key_id(id) {
            return Err("Not a profile key".to_string());
        }
        self.secrets.get(id)
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        let _g = self.guard();
        check_id(id)?;
        if id == INHERIT_ID {
            return Err("The default profile cannot be deleted".to_string());
        }
        self.secrets.delete(id)?;
        let (mut all, default) = self.read_all()?;
        all.retain(|p| p.id != id);
        self.write(&all, default.as_deref())
    }

    pub(crate) fn profile(&self, id: &str) -> Result<Profile, String> {
        let _g = self.guard();
        self.find(id)
    }

    fn find(&self, id: &str) -> Result<Profile, String> {
        check_id(id)?;
        if id == INHERIT_ID {
            return Ok(Profile::inherit());
        }
        self.read()?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| "Unknown profile".to_string())
    }

    fn require_secret_for(&self, p: &Profile) -> Result<(), String> {
        if needs_secret(&p.kind) && self.secrets.get(&p.id)?.is_none() {
            return Err(format!("Profile {} has no key saved", p.name));
        }
        Ok(())
    }

    pub fn require_secret(&self, id: &str) -> Result<(), String> {
        let _g = self.guard();
        self.require_secret_for(&self.find(id)?)
    }

    /// Checks the profile can start and returns the settings the agent is launched with,
    /// isolated from the user's own credentials and provider choice.
    pub fn settings_for_start(&self, id: &str, key_helper: &Path) -> Result<Option<Value>, String> {
        let _g = self.guard();
        let p = self.find(id)?;
        if matches!(p.kind, ProfileKind::AgentAccount { .. }) {
            return Err(TEXT_OTHER_AGENT.to_string());
        }
        self.require_secret_for(&p)?;
        match &p.kind {
            ProfileKind::Gateway { base_url } => check_base_url(base_url)?,
            ProfileKind::Account { .. } => {
                self.account_folder(&p.id)?;
            }
            _ => {}
        }
        let helper = if needs_secret(&p.kind) {
            safe_helper(key_helper)?
        } else {
            key_helper.to_path_buf()
        };
        let mut settings = settings_for(&p, &helper);
        if let Some(Value::Object(s)) = settings.as_mut() {
            isolate(&p.kind, s);
        }
        Ok(settings)
    }
}

impl ProfileStore {
    /// The agent configuration folder a connection's runs take; `None` for the agent's own.
    /// An account's folder is made at first use, private and empty.
    pub fn config_dir_for(&self, id: &str) -> Option<PathBuf> {
        let _g = self.guard();
        let p = self.find(id).ok()?;
        matches!(p.kind, ProfileKind::Account { .. })
            .then(|| self.account_folder(id).ok())
            .flatten()
    }

    /// Each account connection's projects folder, for the session index.
    pub fn account_roots(&self) -> Vec<(String, PathBuf)> {
        let _g = self.guard();
        self.read()
            .unwrap_or_default()
            .into_iter()
            .filter(|p| matches!(p.kind, ProfileKind::Account { .. }))
            .filter_map(|p| {
                let dir = self.account_folder(&p.id).ok()?;
                Some((p.id, dir.join("projects")))
            })
            .collect()
    }

    /// An agent connection's agent and its folder, made private and empty at first use.
    pub(crate) fn agent_account(&self, id: &str) -> Result<(String, PathBuf), String> {
        let _g = self.guard();
        match self.find(id)?.kind {
            ProfileKind::AgentAccount { agent } => Ok((agent, self.account_folder(id)?)),
            _ => Err("Not an agent connection".to_string()),
        }
    }

    /// Removes a connection's record and answers it with its place, so it can be put back.
    pub(crate) fn take(&self, id: &str) -> Result<(usize, Profile), String> {
        let _g = self.guard();
        check_id(id)?;
        let (mut all, default) = self.read_all()?;
        let at = all
            .iter()
            .position(|p| p.id == id)
            .ok_or_else(|| "Unknown profile".to_string())?;
        let taken = all.remove(at);
        self.write(&all, default.as_deref())?;
        Ok((at, taken))
    }

    pub(crate) fn put_back(&self, at: usize, p: Profile) -> Result<(), String> {
        let _g = self.guard();
        let (mut all, default) = self.read_all()?;
        if !all.iter().any(|x| x.id == p.id) {
            all.insert(at.min(all.len()), p);
        }
        self.write(&all, default.as_deref())
    }

    /// Where an account's folder is, made or not.
    pub(crate) fn account_dir(&self, id: &str) -> Option<PathBuf> {
        check_id(id).ok()?;
        Some(self.path.parent()?.join(ACCOUNTS_DIR).join(id))
    }

    fn account_folder(&self, id: &str) -> Result<PathBuf, String> {
        let app = self.path.parent().ok_or(TEXT_FOLDER_REFUSED)?;
        fs::create_dir_all(app).map_err(|e| e.to_string())?;
        let dir = self.account_dir(id).ok_or(TEXT_FOLDER_REFUSED)?;
        private_dir(&app.join(ACCOUNTS_DIR), app)?;
        private_dir(&dir, app)?;
        Ok(dir)
    }

    /// The connection new sessions start on: the stored one while it exists, else "inherit".
    pub fn default_id(&self) -> String {
        let _g = self.guard();
        match self.read_all() {
            Ok((all, Some(id))) if all.iter().any(|p| p.id == id) => id,
            _ => INHERIT_ID.to_string(),
        }
    }

    pub fn set_default_id(&self, id: &str) -> Result<(), String> {
        let _g = self.guard();
        let (all, _) = self.read_all()?;
        match all.iter().find(|p| p.id == id) {
            None if id != INHERIT_ID => return Err("Unknown profile".to_string()),
            Some(p) if matches!(p.kind, ProfileKind::AgentAccount { .. }) => {
                return Err(TEXT_OTHER_AGENT.to_string());
            }
            _ => {}
        }
        self.write(&all, Some(id))
    }

    /// The first successful sign-in while no default is stored makes its connection the default.
    pub fn default_on_sign_in(&self, id: &str) -> Result<(), String> {
        let _g = self.guard();
        let (all, default) = self.read_all()?;
        let other_agent = |p: &Profile| matches!(p.kind, ProfileKind::AgentAccount { .. });
        let usable = id == INHERIT_ID || all.iter().any(|p| p.id == id && !other_agent(p));
        if default.is_some() || !usable {
            return Ok(());
        }
        self.write(&all, Some(id))
    }
}

/// Makes `dir` with mode 0700, or checks the one there is a real folder of the owner of `app`.
/// On Windows only links and reparse points are refused; the folder's owner is not checked.
pub(crate) fn private_dir(dir: &Path, app: &Path) -> Result<(), String> {
    match fs::symlink_metadata(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            #[cfg(unix)]
            let builder = {
                use std::os::unix::fs::DirBuilderExt;
                let mut builder = fs::DirBuilder::new();
                builder.mode(0o700);
                builder
            };
            #[cfg(not(unix))]
            let builder = fs::DirBuilder::new();
            match builder.create(dir) {
                Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => {
                    return Err(e.to_string());
                }
                _ => {}
            }
        }
        Err(e) => return Err(e.to_string()),
        Ok(_) => {}
    }
    let meta = fs::symlink_metadata(dir).map_err(|e| e.to_string())?;
    if !meta.is_dir() || is_link(&meta) {
        return Err(TEXT_FOLDER_REFUSED.to_string());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let owner = fs::metadata(app).map_err(|e| e.to_string())?.uid();
        if meta.uid() != owner {
            return Err(TEXT_FOLDER_REFUSED.to_string());
        }
        if meta.mode() & 0o777 != 0o700 {
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
                .map_err(|e| e.to_string())?;
        }
    }
    #[cfg(not(unix))]
    let _ = app;
    Ok(())
}

#[cfg(windows)]
pub(crate) fn is_link(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    meta.file_type().is_symlink() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
pub(crate) fn is_link(meta: &fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}

impl std::fmt::Debug for ProfileStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProfileStore")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let _ = fs::remove_file(path);
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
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
            default_model: None,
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
        let helper_file = dir.path().join("peroun-key");
        fs::write(&helper_file, "").unwrap();
        let helper = helper_file.as_path();
        assert!(s.settings_for_start("g", helper).is_err());
        assert_eq!(s.settings_for_start("inherit", helper).unwrap(), None);
        assert!(s.settings_for_start("nope", helper).is_err());
        s.save(gateway("g"), Some("k".into())).unwrap();
        let settings = s.settings_for_start("g", helper).unwrap().unwrap();
        assert!(
            settings["apiKeyHelper"]
                .as_str()
                .unwrap()
                .ends_with("peroun-key\" g")
        );
        assert_eq!(settings["env"]["ANTHROPIC_API_KEY"], "");
        assert_eq!(settings["env"]["ANTHROPIC_AUTH_TOKEN"], "");
        assert_eq!(settings["customHeadersHelper"], "");
    }

    #[test]
    fn mcp_entry_ids_are_not_profile_ids() {
        let dir = tempfile::tempdir().unwrap();
        let memory = std::sync::Arc::new(MemoryStore::new());
        struct Shared(std::sync::Arc<MemoryStore>);
        impl SecretStore for Shared {
            fn get(&self, id: &str) -> Result<Option<String>, String> {
                self.0.get(id)
            }
            fn set(&self, id: &str, secret: &str) -> Result<(), String> {
                self.0.set(id, secret)
            }
            fn delete(&self, id: &str) -> Result<(), String> {
                self.0.delete(id)
            }
        }
        let s = ProfileStore::new(&dir.path().join("p.json"), Box::new(Shared(memory.clone())));
        let entry = "mcp-0123456789abcdef01234567";
        let saved = r#"{"env":{"A":"fake-token-1234"}}"#;
        memory.set(entry, saved).unwrap();
        let helper_file = dir.path().join("peroun-key");
        fs::write(&helper_file, "").unwrap();
        for id in [entry, "MCP-0123456789abcdef01234567", "mcp-x"] {
            let err = s.save(gateway(id), Some("k".into())).unwrap_err();
            assert!(err.contains("mcp-"), "{err}");
            assert!(s.delete(id).is_err(), "{id}");
            assert!(s.require_secret(id).is_err(), "{id}");
            assert!(s.settings_for_start(id, &helper_file).is_err(), "{id}");
        }
        let stored = serde_json::to_string(&[gateway(entry)]).unwrap();
        fs::write(dir.path().join("p.json"), stored).unwrap();
        assert_eq!(s.list().unwrap().len(), 1);
        assert_eq!(memory.get(entry).unwrap().as_deref(), Some(saved));
    }

    #[test]
    fn default_model_also_outranks_a_settings_file_model_env() {
        let p = Profile {
            default_model: Some("model-test-1".into()),
            ..gateway("g")
        };
        let s = settings_for(&p, Path::new("/opt/peroun-key")).unwrap();
        assert_eq!(s["env"]["ANTHROPIC_MODEL"], "model-test-1");
        let none = settings_for(&gateway("g"), Path::new("/opt/peroun-key")).unwrap();
        assert!(none["env"].get("ANTHROPIC_MODEL").is_none());
    }

    #[test]
    fn default_model_must_be_a_plain_id() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        for bad in ["", "two words", "line\nbreak"] {
            let p = Profile {
                default_model: Some(bad.into()),
                ..gateway("g")
            };
            assert!(s.save(p, None).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn an_account_start_fails_when_its_folder_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        let p = Profile {
            kind: ProfileKind::Account {
                sign_in: AccountSignIn::Subscription,
            },
            ..gateway("acct-fake-1")
        };
        s.save(p, None).unwrap();
        let helper = dir.path().join("peroun-key");
        assert!(s.settings_for_start("acct-fake-1", &helper).is_ok());
        let folder = s.account_dir("acct-fake-1").unwrap();
        fs::remove_dir(&folder).unwrap();
        fs::write(&folder, "").unwrap();
        let err = s.settings_for_start("acct-fake-1", &helper).unwrap_err();
        assert_eq!(err, TEXT_FOLDER_REFUSED);
        #[cfg(unix)]
        {
            let elsewhere = dir.path().join("elsewhere");
            fs::create_dir(&elsewhere).unwrap();
            fs::remove_file(&folder).unwrap();
            std::os::unix::fs::symlink(&elsewhere, &folder).unwrap();
            let err = s.settings_for_start("acct-fake-1", &helper).unwrap_err();
            assert_eq!(err, TEXT_FOLDER_REFUSED);
        }
    }

    #[test]
    fn missing_helper_says_how_to_build_it() {
        let dir = tempfile::tempdir().unwrap();
        let err = safe_helper(&dir.path().join("peroun-key")).unwrap_err();
        assert!(err.contains("cargo build -p peroun-secrets"), "{err}");
    }

    fn agent(id: &str, agent: &str) -> Profile {
        Profile {
            id: id.into(),
            name: "Fake agent".into(),
            kind: ProfileKind::AgentAccount {
                agent: agent.into(),
            },
            models: None,
            default_model: None,
            has_secret: false,
        }
    }

    #[test]
    fn an_agent_connection_is_never_the_default() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path());
        assert_eq!(
            s.save(agent("conn-fake", "no-such-agent"), None),
            Err(TEXT_NO_KIND.to_string())
        );
        if s.save(agent("conn-fake", "codex-acp"), None).is_err() {
            return;
        }
        let (row, folder) = s.agent_account("conn-fake").unwrap();
        assert_eq!(row, "codex-acp");
        assert!(folder.is_dir() && folder.ends_with("accounts/conn-fake"));
        assert_eq!(
            s.set_default_id("conn-fake"),
            Err(TEXT_OTHER_AGENT.to_string())
        );
        s.default_on_sign_in("conn-fake").unwrap();
        assert_eq!(s.default_id(), INHERIT_ID);
        s.save(gateway("gw-fake"), Some("FAKE-key".into())).unwrap();
        assert!(s.agent_account("gw-fake").is_err());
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
