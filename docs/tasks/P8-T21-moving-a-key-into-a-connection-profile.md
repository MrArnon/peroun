---
id: P8-T21
title: "Moving a key into a connection profile"
plan: plan-8b-agent-configuration-follow-up
status: done
depends_on: [P8-T14]
test_commit: a2e63af80677a41000155885b30439e7005fa4eb
feat_commit: d1fee9998927c68af81d59d3e3adf65c7ba7a3bf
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
  writable level (Plan 8's `ConfigIds::entry` only, kind `Settings`, not managed, not command line;
  a `plg-`, `imp-` or `oth-` id, which `ConfigIds` never holds, answers Plan 8's `GONE`);
  `name` must be on `MOVABLE_KEYS` (else "Only the agent's key can be moved to a profile"),
  compared as the agent reads environment names: exactly on macOS and Linux, without regard to
  case on Windows, where the profile still keeps the name as `MOVABLE_KEYS` spells it;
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
- **The order in `save_with`** (P8-T14, frozen): the hash check, `gate`, `fits`, then
  `before_write`, then `backups.before`, then `write_held`. A changed file, an invalid text or a
  cancelled question answers before the keychain is touched.
- **`before_write(deps, held, old)`.** `old` is the bytes the hash check read (the file as it is
  now, which equals the preview's base); `held.bytes` is the new text, without the key. It parses
  `old` with Plan 8's parser and takes `env.<name>` (missing or not a string:
  `Err(TEXT_KEY_NOT_STORED)`, nothing stored), calls `deps.keys.save_key(profile, value)`, then
  `deps.keys.read_key(&profile.id)` and compares it with the value. On any failure once `save_key`
  was called (its own `Err`, a `read_key` `Err`, or a different answer) it calls
  `deps.keys.forget(&profile.id)`: when that succeeds the answer is `Err(TEXT_KEY_NOT_STORED)`
  (nothing changed, no profile left), when it fails `Err(TEXT_KEY_PROFILE_LEFT)` with the profile's
  name. `save_with` then writes nothing. The value is never in an error, a log or a `Debug`.
- **`after_write_failed(deps, held, err)`.** P8-T14's `save_with` calls it for any failure after a
  successful `before_write`: `backups.before` failing, `write_held` answering `Err`, or `write_held`
  answering `Ok(false)` (a conflict at the write). It answers `TEXT_KEY_IN_BOTH` with the profile's
  name (the profile stays with the key, the file still holds it); `err` is dropped, since the
  profile line says what the owner needs and a write error never names the value.
- **`after_write(deps, held)`.** P8-T14's `save_with` calls it after the write landed. For every
  backup of that file (`deps.state.backups.list(path)`, the one the write rule took just before
  this write included), it reads the bytes, and when they parse as settings and hold `env.<name>`
  equal to the moved value, applies `peroun_config::document::apply(text, &[Edit::Remove(["env",
  name])])` and writes the result back with `Backups::replace`. A backup it cannot read, parse or
  rewrite is counted, and the answer is `Some(TEXT_KEY_BACKUPS_LEFT)` with that count ("N backups
  of this file still hold the key; delete them from Backups…"), which `save_with` answers as
  `ConfigSaved::Saved.warning`; else `None`. The value is compared in the core and never leaves it.
- **Reach.** The save is a settings write of category Environment: Plan 8's notices and reach, and
  `watch.wrote`.

## Interfaces

Copied verbatim from P8-T14 and Plan 8:

```rust
pub fn move_key_with(deps: &ConfigDeps<'_>, item_id: &str, name: &str, profile_name: &str)
    -> Result<Preview, String>;
pub fn before_write(deps: &ConfigDeps<'_>, held: &Held, old: Option<&[u8]>)
    -> Result<(), String>;                                 // old: the bytes the hash check read
pub fn after_write_failed(deps: &ConfigDeps<'_>, held: &Held, err: String) -> String;
pub fn after_write(deps: &ConfigDeps<'_>, held: &Held) -> Option<String>;
pub trait KeyStore: Send + Sync {
    fn save_key(&self, profile: Profile, secret: &str) -> Result<(), String>;
    fn read_key(&self, profile_id: &str) -> Result<Option<String>, String>;
    fn forget(&self, profile_id: &str) -> Result<(), String>; }
pub struct ProfileKeys<'a> { pub profiles: &'a ProfileStore }
    // read_key = ProfileStore::read_secret, forget = ProfileStore::delete
pub trait SecretStore { fn get(&self, id: &str) -> Result<Option<String>, String>;
    fn set(&self, id: &str, secret: &str) -> Result<(), String>;
    fn delete(&self, id: &str) -> Result<(), String>; }                  // peroun_secrets
impl ProfileStore { pub fn new(path: &Path, secrets: Box<dyn SecretStore + Send + Sync>)
    -> ProfileStore; pub fn list(&self) -> Result<Vec<Profile>, String>;
    pub fn delete(&self, id: &str) -> Result<(), String>;
    pub(crate) fn read_secret(&self, id: &str) -> Result<Option<String>, String>; } // profiles.rs
impl Backups { pub fn list(&self, path: &Path) -> Vec<Backup>;
    pub fn read(&self, path: &Path, id: &str) -> io::Result<Vec<u8>>;
    pub fn replace(&self, path: &Path, id: &str, bytes: &[u8]) -> io::Result<()>; }
pub fn apply(text: &str, edits: &[Edit]) -> Result<String, Problem>;   // peroun_config::document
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
temporary profiles file, one `ProfileStore` over `peroun_secrets::MemoryStore` wrapped in
`ProfileKeys` (and `KeyStore` fakes that fail), and made-up keys (`FAKE_KEY_…`):

- `move_offered_for_the_two_names_only`: `ANTHROPIC_API_KEY` and `ANTHROPIC_AUTH_TOKEN` give a
  preview and `GITHUB_TOKEN` answers the line, on every system; under `#[cfg(not(windows))]`,
  `anthropic_api_key` answers the line; under `#[cfg(windows)]` (the hosted Windows runner) it
  gives a preview.
- `preview_removes_the_entry_and_warns`: the diff removes one line (and `env` when it empties), the
  warning names the profile, other keys keep their bytes.
- `the_value_never_leaves_the_core`: the made-up value is in no field of the preview's JSON, of the
  saved answer, of any error, of `format!("{:?}", held)`, and in no captured log line.
- `keychain_first_then_the_file`: a `KeyStore` that records the order and the file's bytes at the
  moment of `save_key` shows the key was stored while the file still held it, and the file no
  longer holds it after the save; the profile is listed with `has_secret`.
- `keychain_failure_writes_nothing`: a `save_key` that fails, and a `read_key` that answers another
  value, each answer `TEXT_KEY_NOT_STORED` and leave the file byte for byte; no backup is made; the
  fake's `forget` was called once with the profile's id.
- `keychain_failure_leaves_no_profile`: the real `ProfileStore` over a `SecretStore` whose `set`
  fails (and `get` and `delete` work), wrapped in `ProfileKeys`: the save answers
  `TEXT_KEY_NOT_STORED` and `profiles.list()` equals its list before; with `get` answering another
  value, the same; with `set` and `delete` both failing, the answer is `TEXT_KEY_PROFILE_LEFT`
  naming
  the profile, and the file is unchanged.
- `file_failure_keeps_both`: a file changed after the preview answers `Conflict` before the keychain
  is touched; a write made to fail after `before_write` (a read-only folder on Unix), a
  `backups.before` made to fail (the backups folder read-only), and a `KeyStore` fake whose
  `save_key` changes the file's bytes (a change landing between the check and the write, so
  `write_held` answers its conflict) each answer `TEXT_KEY_IN_BOTH`; the file still holds the key
  and the profile holds it too.
- `cancelled_or_invalid_saves_touch_no_keychain`: a `Then::MoveKey` preview made directly through
  `preview_then_with` with one more edit that sets a value Plan 8's checks refuse answers `Invalid`
  at the save, and one whose extra edit adds a code key the fake `Consent` refuses answers
  `Cancelled`; neither calls a `KeyStore` method, and the retry after the cancellation, with the
  fake agreeing, stores one profile only.
- `only_config_ids_move`: `move_key_with` of a `plg-1`, `imp-1` or `oth-1` id answers `GONE` and
  calls no `KeyStore` method.
- `gateway_profile_when_the_base_url_passes`: `https://gateway.invalid` gives `Gateway`;
  `http://gateway.invalid` and a URL with a user part give `AnthropicApiKey`; `http://localhost:9`
  gives `Gateway`.
- `masked_or_missing_values_are_problems`: no `env.<name>`, an empty value, a number, and a value of
  `MAX_ENV_VALUE_CHARS` + 1 characters answer the problem; one of `MAX_ENV_VALUE_CHARS` moves.
- `profile_name_limits_hold`: names of 1 and `MAX_PROFILE_NAME_CHARS` characters pass, empty, one
  more and one with a control character are refused.
- `moves_reach_sessions_as_environment`: the `announce` closure gets one `Written` with category
  Environment, and `watch.wrote` was called for the file.
- `moved_key_leaves_no_backup_in_clear`: with two earlier backups holding the key and one not,
  after the move no file under the backups folder holds the value, the other entries of each
  backup keep their bytes, and the backup without the key is unchanged; a backup made unreadable
  (Unix permissions) is left as it is and the answer's warning says 1 backup still holds it.
- Test support: the `test(P8-T21)` commit deletes `crates/peroun-config/tests/smoke_8b_d.rs` and
  `app/src-tauri/tests/config_stubs_8b_d.rs`.

## Steps

- [ ] Test author (blind): the tests above, from this file and the spec; delete lane D's stub
  tests in the same commit.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commits `test(P8-T21): …` and `feat(P8-T21): …`; review; set this task `done`.
