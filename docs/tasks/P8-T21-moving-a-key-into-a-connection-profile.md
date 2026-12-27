---
id: P8-T21
title: "Moving a key into a connection profile"
plan: plan-8b-agent-configuration-follow-up
status: todo
depends_on: [P8-T14]
test_commit: null
feat_commit: null
---

# P8-T21: Moving a key into a connection profile

Lane D, first. Plan: `docs/plans/plan-8b-agent-configuration-follow-up.md`; spec Section 9 and
Decisions 23 to 26. The agent's key, kept in clear in a settings file's `env`, moves into a new
connection profile's keychain entry; the settings file loses it only once the keychain holds it.

## Files

- Modify: `app/src-tauri/src/config/move_key.rs`
- Tests: new `app/src-tauri/tests/config_move_key.rs` (with `peroun_secrets::MemoryStore` and a
  temporary profiles file). The test author deletes lane D's stub tests,
  `crates/peroun-config/tests/smoke_8b_d.rs` and `app/src-tauri/tests/config_stubs_8b_d.rs`, in the
  `test(P8-T21)` commit
- Changelog: `changelog.d/config-move-key.added.md` ("The agent's key can be moved from a settings
  file into a connection profile kept in the system keychain.")

## Behaviour

- **`move_key_with(deps, item_id, name, profile_name)`.** `item_id` names a settings item of a
  writable level (Plan 8's `ConfigIds::entry`, kind `Settings`, not managed, not command line);
  `name` must be on `MOVABLE_KEYS` (else "Only the agent's key can be moved to a profile");
  `profile_name`, trimmed, must have 1 to `MAX_PROFILE_NAME_CHARS` characters and no control
  character. The core reads the file now (Plan 8's `settings_now`), takes `env.<name>`: it must be a
  string of 1 to `MAX_ENV_VALUE_CHARS` characters (else the problem "This entry has no value to
  move"). The profile: id `key-` and the first 12 hex digits of the SHA-256 of the canonical path,
  the name and the clock (`now_ms`), name `profile_name`; kind `Gateway { base_url }` when the same
  file's `env.ANTHROPIC_BASE_URL` is a string `profiles::check_base_url` accepts, else
  `AnthropicApiKey`; no models, no default model. The answer is `preview_then_with` of one edit
  (`Remove(["env", name])`, and `env` too when it is left empty) with
  `Then::MoveKey { name, profile }`, and the warning `TEXT_KEY_WARNING` with the profile's name; the
  value is in neither.
- **`before_write(deps, held)`.** Called by `save_with` for a `Then::MoveKey` preview after the
  hash check of the file passed and before the write: it reads `env.<name>` from the bytes the hash
  check read (the file as it is now, which equals the preview's base), calls
  `deps.keys.save_key(profile, value)`, then `deps.keys.read_key(&profile.id)` and compares it with
  the value; any failure or a different answer is `Err(TEXT_KEY_NOT_STORED)`, so `save_with` writes
  nothing and answers it. When the write after it fails, `save_with` answers `TEXT_KEY_IN_BOTH` with
  the profile's name (the profile stays). The value is never in an error, a log or a `Debug`.
- **Reach.** The save is a settings write of category Environment: Plan 8's notices and reach, and
  `watch.wrote`.

## Interfaces

Copied verbatim from P8-T14 and Plan 8:

```rust
pub fn move_key_with(deps: &ConfigDeps<'_>, item_id: &str, name: &str, profile_name: &str)
    -> Result<Preview, String>;
pub fn before_write(deps: &ConfigDeps<'_>, held: &Held) -> Result<(), String>;
pub trait KeyStore: Send + Sync {
    fn save_key(&self, profile: Profile, secret: &str) -> Result<(), String>;
    fn read_key(&self, profile_id: &str) -> Result<Option<String>, String>; }
pub struct ProfileKeys<'a> { pub profiles: &'a ProfileStore,
    pub secrets: &'a (dyn SecretStore + Send + Sync) }
pub enum Then { RecordOff(OffRecord), DropOff(String), MoveKey { name: String, profile: Profile } }
pub struct Held { pub entry: ConfigEntry, pub base_hash: Option<String>,
    pub bytes: Option<Vec<u8>>, pub then: Option<Then> }                 // config/previews.rs
pub fn preview_then_with(deps: &ConfigDeps<'_>, target: &ConfigTarget, edits: &[Edit],
    base_hash: Option<&str>, then: Option<Then>) -> Result<Preview, String>;   // Plan 8
pub fn save_with(deps: &ConfigDeps<'_>, preview_id: &str) -> Result<ConfigSaved, String>;
pub struct Profile { pub id: String, pub name: String, pub kind: ProfileKind,
    pub models: Option<Models>, pub default_model: Option<String>, pub has_secret: bool }
pub enum ProfileKind { Inherit, AnthropicApiKey, Bedrock { region: String,
    aws_profile: Option<String> }, Vertex { project_id: String, region: String },
    Gateway { base_url: String } }                                       // profiles.rs (Plan 2)
pub(crate) fn check_base_url(raw: &str) -> Result<(), String>;      // profiles.rs, from P8-T14
```

## Tests

`app/src-tauri/tests/config_move_key.rs`, over a temporary config directory, a known folder, a
temporary profiles file, `ProfileKeys` over `peroun_secrets::MemoryStore` (and fakes that fail),
and made-up keys (`FAKE_KEY_…`):

- `move_offered_for_the_two_names_only`: `ANTHROPIC_API_KEY` and `ANTHROPIC_AUTH_TOKEN` give a
  preview; `GITHUB_TOKEN` and `anthropic_api_key` on Linux answer the line (names compare as the
  agent reads them: exact on macOS and Linux, without regard to case on Windows).
- `preview_removes_the_entry_and_warns`: the diff removes one line (and `env` when it empties), the
  warning names the profile, other keys keep their bytes.
- `the_value_never_leaves_the_core`: the made-up value is in no field of the preview's JSON, of the
  saved answer, of any error, of `format!("{:?}", held)`, and in no captured log line.
- `keychain_first_then_the_file`: a `KeyStore` that records the order and the file's bytes at the
  moment of `save_key` shows the key was stored while the file still held it, and the file no
  longer holds it after the save; the profile is listed with `has_secret`.
- `keychain_failure_writes_nothing`: a `save_key` that fails, and a `read_key` that answers another
  value, each answer `TEXT_KEY_NOT_STORED` and leave the file byte for byte; no backup is made.
- `file_failure_keeps_both`: a file changed after the preview answers `Conflict` before the keychain
  is touched; a write made to fail after `before_write` (a read-only folder on Unix) answers
  `TEXT_KEY_IN_BOTH`, the file still holds the key and the profile holds it too.
- `gateway_profile_when_the_base_url_passes`: `https://gateway.invalid` gives `Gateway`;
  `http://gateway.invalid` and a URL with a user part give `AnthropicApiKey`; `http://localhost:9`
  gives `Gateway`.
- `masked_or_missing_values_are_problems`: no `env.<name>`, an empty value, a number, and a value of
  `MAX_ENV_VALUE_CHARS` + 1 characters answer the problem; one of `MAX_ENV_VALUE_CHARS` moves.
- `profile_name_limits_hold`: names of 1 and `MAX_PROFILE_NAME_CHARS` characters pass, empty, one
  more and one with a control character are refused.
- `moves_reach_sessions_as_environment`: the `announce` closure gets one `Written` with category
  Environment, and `watch.wrote` was called for the file.
- Test support: the `test(P8-T21)` commit deletes `crates/peroun-config/tests/smoke_8b_d.rs` and
  `app/src-tauri/tests/config_stubs_8b_d.rs`.

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec; delete lane D's stub
  tests in the same commit.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commits `test(P8-T21): …` and `feat(P8-T21): …`; review; set this task `done`.
