---
id: P8-T07
title: "Provenance and notices"
plan: plan-8-agent-configuration
status: done
depends_on: [P8-T02]
test_commit: 822f1ff2ceff715659e8ddf9094a1c43de1c28c8
feat_commit: 91c591c160569c70602496f362b1060f1505cacf
---

# P8-T07: Provenance and notices

Lane D. Plan: `docs/plans/plan-8-agent-configuration.md`; spec Sections 3 and 9. Which level sets
which key, asked of the agent library's own merge through the sidecar; which categories a write
changed and whether they apply now or after a restart; the open sessions a write reaches, and one
notice to each.

## Files

- Modify: `sidecar/src/claude/config.ts` (below its frozen constants),
  `crates/peroun-config/src/applies.rs`, `app/src-tauri/src/config/{provenance,notice}.rs`, the
  `post_notice` method in `app/src-tauri/src/agent/host.rs`
- Create: `app/src-tauri/tests/fake-sidecar-config.mjs`, a fake sidecar of its own (the shared
  `fake-sidecar.mjs` stays untouched): it answers `config/resolve` from
  `fixtures/config/provenance/<name>.json` (the name from its `PEROUN_FAKE_PROVENANCE` variable),
  appends each call's method and `cwd` as one JSON line to the file `PEROUN_FAKE_LOG` names, and with
  `PEROUN_FAKE_SILENT=1` never answers `config/resolve`; every other method it answers as
  `fake-sidecar.mjs` does (its handlers copied, `session/start` included), so P8-T12 opens
  sessions on it
- Tests: new `sidecar/tests/config-resolve.test.ts` (with a fake `resolve` and the answers in
  `fixtures/config/provenance/`), `crates/peroun-config/tests/applies.rs`,
  `app/src-tauri/tests/config_notice.rs` (with `fake-sidecar-config.mjs`). The test author deletes
  lane D's stub tests, `crates/peroun-config/tests/smoke_d.rs`,
  `app/src-tauri/tests/config_stubs_d.rs` and `sidecar/tests/config-stubs-d.test.ts`, in the
  `test(P8-T07)` commit (spec Decision 53)
- Changelog: `changelog.d/agent-configuration-notices.added.md` ("Open sessions say when a change to
  the agent's configuration needs a restart.")

## Behaviour

- **The sidecar.** `resolveConfig(cwd, deps)` calls `deps.resolve` (the library's `resolveSettings`
  by default, as `readAgentSettings` does) with `{ cwd, settingSources: ["user", "project",
  "local"] }`, and on `win32` without `readRegistryPolicy` so the library reads the registry policy,
  within `PROVENANCE_TIMEOUT_MS`. From the library's answer, in the shape P8-S1's E3 recorded:
  - `tiers`: per source the library reports (at most `MAX_TIERS`), `source` as the library names it
    (cut to 32 characters: `user`, `project`, `local`, `managed`, `flag`, low to high as the
    library lists them), `path` when the source names a file (an absolute path of at most 4,096
    characters, else `null`; the managed tier names `policyOrigin` instead and has `null`), and
    `keys`: the dotted paths of every leaf the source's settings set, objects descended, lists and
    `hooks.<Event>` as one key, `env.<NAME>` per variable, each at most `MAX_KEY_PATH_CHARS` (a
    longer one is left out), at most `MAX_TIER_KEYS` (the rest left out); no value is ever copied;
  - `effective`: `model` (a string by the sidecar's `modelOverride` test, else `null`),
    `defaultMode` after `filterEscalatingDefaultMode` (one of the known modes, else `null`),
    `outputStyle` (at most `MAX_STYLE_NAME_CHARS` characters without control characters, else
    `null`), `envModel` (the effective `env.ANTHROPIC_MODEL`, a string by the same
    `modelOverride` test, else `null`; it outranks `model`), and `disableAllHooks`,
    `managedHooksOnly` (`allowManagedHooksOnly`) and `managedRulesOnly`
    (`allowManagedPermissionRulesOnly`) as `true` only when `true`;
  - `error`: `null`, or "The agent's settings could not be read" on a rejection, a throw or a
    time-out, with `tiers` empty.
  `main.ts` already routes `config/resolve` to it (P8-T02).
- **The host's call.** `resolve_with(host, cwd)` sends `config/resolve` through the host's sidecar
  with an absolute canonical `cwd` (else it answers `Err(TEXT_NOT_KNOWN)` without a call), waits up
  to `PROVENANCE_TIMEOUT_MS` plus 2,000 ms, and decodes the answer by the same caps; a sidecar that
  is not running, a time-out or an answer that does not decode is an `Err`, which the overview
  turns into `TEXT_FALLBACK`. `resolve(app, cwd)` takes the app's `AgentHost` and calls it.
- **Categories.** `changed(old, new)` compares two settings values and answers each category whose
  keys differ, in the order of `Category`: `permissions.*` → Permissions, `env` → Environment,
  `model` → Model, `env.ANTHROPIC_MODEL` → Environment and Model, `statusLine` → StatusLine,
  `outputStyle` → OutputStyle, `hooks` and
  `disableAllHooks` → Hooks, any other key → Other. A Markdown write's category is its kind
  (Instructions, Memory, Agents, Commands, Skills, OutputStyles). `applies(c)` answers by P8-S1's
  E4 table: `Now` for Permissions, Environment, Hooks and OutputStyle; `NewSession` for Model and
  Agents; `Restart` for Instructions, Memory, Commands, Skills, OutputStyles, StatusLine and
  `Other`.
- **Reach.** `reached(written, live)` answers the keys of the open sessions whose `agentId` is
  absent
  and whose folder, canonical, is the written folder, for the project's `settings.json`; the
  folder or inside it for the project's `settings.local.json` when the folder holds `.git` (else
  the folder only), and for the project's Markdown items and memory; every open default-agent
  session for the user level; none for managed (P8-S1's E1: a session in a subfolder never reads
  the project's `settings.json`).
- **Notices.** `announce_with(host, live, written)` posts to each session `reached` answers,
  through `host.post_notice(key, text)`, `TEXT_NOTICE_RESTART` when any of the write's categories
  needs a restart, else `TEXT_NOTICE_NEW` when any reaches new sessions only, else
  `TEXT_NOTICE_NOW`, with `{list}` the categories' words from
  `CATEGORY_WORDS` joined by ", " ("hooks, model", "status line, output style", "other settings").
  `announce(app, written)` takes the app's host and its live sessions and calls it.
  `post_notice` appends `{ kind: "notice", text }` to the session's
  history as any agent event (so a reloaded webview sees it) and emits it on `agent://event`; an
  unknown or closed key posts nothing.
- **Preview reach.** `reach_of(written, live)` answers the `Reach` a preview shows: `sessions` the
  count `reached` answers, `restart` the count that would get the restart line, `categories` the
  words.

## Interfaces

From P8-T02, copied verbatim:

```rust
// peroun-config (applies.rs)
pub enum Category { Instructions, Memory, Permissions, Environment, Model, StatusLine,
    OutputStyle, Hooks, Agents, Commands, Skills, OutputStyles, Other }
pub enum Applies { Now, Restart, NewSession }
pub fn applies(c: Category) -> Applies;
pub fn changed(old: &Value, new: &Value) -> Vec<Category>;
// host
pub struct Written { pub level: Level, pub folder: Option<PathBuf>, pub kind: ItemKind,
    pub categories: Vec<Category> }
// config/provenance.rs, config/notice.rs (P8-T07)
pub fn resolve_with(host: &AgentHost, cwd: &Path) -> Result<ConfigProvenance, String>;
pub fn resolve(app: &AppHandle, cwd: &Path) -> Result<ConfigProvenance, String>; // calls resolve_with
pub fn reached(written: &Written, live: &[LiveSession]) -> Vec<String>;   // session keys
pub fn reach_of(written: &Written, live: &[LiveSession]) -> Reach;
pub fn announce_with(host: &AgentHost, live: &[LiveSession], written: &Written);
pub fn announce(app: &AppHandle, written: &Written);                       // calls announce_with
impl AgentHost { pub fn post_notice(&self, key: &str, text: &str); }        // agent/host.rs
```

```ts
// sidecar/src/claude/config.ts
export type Resolve = (opts: { cwd: string; settingSources: string[];
  readRegistryPolicy?: () => unknown }) => Promise<unknown>;
export function resolveConfig(cwd: string, deps?: { resolve?: Resolve; platform?: string;
  timeoutMs?: number }): Promise<ConfigProvenance>;
```

Also used: the spec's `ConfigProvenance` and `ConfigTier`, `Reach`, `LiveSession`, the
`TEXT_NOTICE_*` lines and `CATEGORY_WORDS`, and the constants at the top of `config.ts`.

## Tests

- `resolve_answers_key_paths_only` (`sidecar/tests/config-resolve.test.ts`): for each recorded
  answer
  in `fixtures/config/provenance/`, the tiers' keys are the expected paths, and the JSON of the
  result holds none of the fixture's values (environment values, rule strings, commands).
- `resolve_caps_hold`: `MAX_TIERS`, `MAX_TIER_KEYS` and `MAX_KEY_PATH_CHARS` at N and N + 1; a path
  that is not absolute becomes `null`.
- `resolve_times_out`: a `resolve` that never settles answers the error after `timeoutMs` (an
  injected 50 ms).
- `resolve_errors_are_reported`: a rejection and a throw.
- `registry_policy_is_read_on_windows`: with `platform: "win32"` no `readRegistryPolicy` is passed;
  with `darwin` and `linux` none is needed.
- `env_model_is_answered`: a fixture whose `env.ANTHROPIC_MODEL` and `model` differ answers both,
  and `envModel` holds no other `env` value.
- `provenance_goes_through_the_sidecar` (`app/src-tauri/tests/config_notice.rs`): `resolve_with` on
  an `AgentHost` over `fake-sidecar-config.mjs` logs one `config/resolve` with the canonical folder,
  and its answer is decoded; with `PEROUN_FAKE_SILENT=1` it gives an `Err` after the wait.
- `provenance_needs_an_absolute_folder`: a relative path sends nothing and answers `Err`.
- `changed_categories` (`crates/peroun-config/tests/applies.rs`): one change per category, two at
  once, none; `env.ANTHROPIC_MODEL` gives Environment and Model.
- `applies_follows_the_probe`: every category answers as P8-S1's table says (Model and Agents
  `NewSession`); `Other` restarts.
- `sessions_reached_by_level_and_folder`: user reaches all default-agent sessions; a project
  `settings.json` write reaches the session in the folder and not one in a subfolder; a local one
  reaches a subfolder's session when the folder holds `.git` and not otherwise; a project
  `CLAUDE.md` write reaches both; a sibling folder with a common prefix is not reached; `reach_of`
  counts them and the restarts.
- `other_agents_get_no_notice`: an ACP session in the folder is not reached.
- `one_notice_per_session_per_write`: a write with three categories posts one line per session.
- `notice_text_says_restart_or_now`: the two lines, with the categories listed in words ("status
  line", "output style", "other settings"), never enum names.
- `post_notice_reaches_history_and_webview`: the notice is in the session's history and emitted
  once; an unknown key posts nothing; `announce_with` on the fake host posts through it.
- Test support: the host tests start `app/src-tauri/tests/fake-sidecar-config.mjs` (this task's,
  created with the tests) as the sidecar. It answers `config/resolve` from
  `fixtures/config/provenance/<name>.json`, `<name>` from its `PEROUN_FAKE_PROVENANCE` variable;
  appends each call's method and `cwd` as one JSON line to the file `PEROUN_FAKE_LOG` names; with
  `PEROUN_FAKE_SILENT=1` never answers `config/resolve`; and answers every other method as
  `fake-sidecar.mjs` does (its handlers copied, `session/start` included), which stays untouched.
- Test support: the `test(P8-T07)` commit deletes lane D's stub tests,
  `crates/peroun-config/tests/smoke_d.rs`, `app/src-tauri/tests/config_stubs_d.rs` and
  `sidecar/tests/config-stubs-d.test.ts`, whose stubs this task fills.

## Steps

- [ ] Test author (blind): the tests above, from this file, the spec and the fixtures; write
  `fake-sidecar-config.mjs` and delete lane D's three stub tests in the same commit.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commits `test(P8-T07): …` and `feat(P8-T07): …`; review; set this task `done`.
