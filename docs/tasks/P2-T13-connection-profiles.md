---
id: P2-T13
title: "Connection profiles"
plan: plan-2-chat-and-agents
status: in-progress
depends_on: [P2-T08]
test_commit: 8812c97
feat_commit: null
---

# P2-T13: Connection profiles

**Files:** `crates/peroun-secrets/src/{lib.rs,bin/peroun-key.rs}`, `app/src-tauri/src/profiles.rs`,
`app/ui/src/profiles/{ProfilesPanel.tsx,ProfileForm.tsx}`; Tests:
`crates/peroun-secrets/tests/secrets.rs`, `app/src-tauri/tests/profiles.rs`, `app/ui/tests/profiles/*.test.tsx`.

**Interfaces (Produces):**

```rust
pub enum ProfileKind { Inherit, AnthropicApiKey, Bedrock { region: String, aws_profile: Option<String> },
    Vertex { project_id: String, region: String }, Gateway { base_url: String } }
pub struct Profile { pub id: String, pub name: String, pub kind: ProfileKind,
    pub models: Option<Models>, pub has_secret: bool }
pub struct Models { pub opus: Option<String>, pub sonnet: Option<String>, pub haiku: Option<String> }
pub fn settings_for(profile: &Profile, key_helper: &Path) -> Option<serde_json::Value>;
pub trait SecretStore { fn get(&self, id: &str) -> Result<Option<String>, String>;
    fn set(&self, id: &str, secret: &str) -> Result<(), String>; fn delete(&self, id: &str) -> Result<(), String>; }
pub struct KeyringStore;   // service "dev.peroun.desktop", account = profile id
pub struct MemoryStore;    // for tests
```

**Behaviour:** Profiles are stored in `profiles.json` (app data, `0600`) without secrets; `Inherit`
(id `inherit`, always present, not deletable) is the default. `settings_for`: Inherit → `None`;
AnthropicApiKey → `{ env: { ANTHROPIC_BASE_URL: "https://api.anthropic.com" }, apiKeyHelper }`;
Gateway → `{ env: { ANTHROPIC_BASE_URL: base_url }, apiKeyHelper }`; Bedrock →
`{ env: { CLAUDE_CODE_USE_BEDROCK: "1", AWS_REGION, AWS_PROFILE? } }`; Vertex →
`{ env: { CLAUDE_CODE_USE_VERTEX: "1", CLOUD_ML_REGION, ANTHROPIC_VERTEX_PROJECT_ID } }`; `models`
set `ANTHROPIC_DEFAULT_OPUS_MODEL`/`_SONNET_`/`_HAIKU_`. `apiKeyHelper` is the quoted path of
`peroun-key` followed by the profile id. `peroun-key <id>` prints the secret and exits 0, or
prints nothing to stdout, a message to stderr, and exits 1 when missing. Starting a session whose
profile needs a secret that is missing fails with "Profile <name> has no key saved". The profile is
shown on every chat header. Commands: `profiles_list`, `profile_save(profile, secret?)`,
`profile_delete(id)`.

**Tests:** `settings_inherit_is_none`, `settings_api_key_and_gateway_use_helper`, `settings_bedrock_env`,
`settings_vertex_env`, `models_set_default_model_env`, `helper_path_is_quoted`, `profiles_file_has_no_secrets`,
`profiles_file_mode_0600` (unix), `inherit_cannot_be_deleted`, `missing_secret_start_error_names_profile`,
`peroun_key_prints_secret_or_fails` (with `MemoryStore` injected through an env var pointing at a
test file store in test builds only); UI `profile_form_never_echoes_secret`, `profile_shown_in_chat_header`.
