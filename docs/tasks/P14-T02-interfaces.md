---
id: P14-T02
title: "Interfaces and frozen files"
plan: plan-14-release-1-3-1
status: todo
depends_on: [P14-S1]
test_commit: null
feat_commit: null
---

# P14-T02: Interfaces and frozen files

Branch `lane/p14-t02` from `lane/p14-int`; merged before any lane starts. It adds every entry
point one lane calls in another lane's code, as a stub with the final signature, and every hunk
in a shared file the lanes need, so the lanes stay file-disjoint. Real (small) parts: the types,
the host and sidecar plumbing of the connection's environment, the resume promise, the power
count source's wiring, the budgets. One agent writes the interface tests first, then the code (no
blind author: the tests pin signatures and plumbing).

## Rust

- `crates/peroun-agents/src/table.rs` (real, frozen): `AccountSpec`, `StatusProbe`, `Answer`,
  `SignOut`, `FixedConfig` as spec A2 (each `Clone, Copy, Debug, PartialEq, Eq`; `Os` from
  `peroun_paths`); `AgentRow.account: Option<&'static AccountSpec>`;
  `pub fn account_on(row: &AgentRow, os: Os) -> Option<&'static AccountSpec>` (real: the spec
  when `systems` holds `os`).
- `crates/peroun-agents/src/rows.rs`: `account: None` on every row (lane A fills two). The
  `AgentRow` literals in `crates/peroun-agents/tests/{table,smoke}.rs` gain `account: None`
  (named changes, nothing else).
- `app/src-tauri/src/profiles.rs` (real variant, frozen arms): `ProfileKind::AgentAccount {
  agent: String }`; every exhaustive `match` gets an arm that treats it as no default-agent
  settings (`settings_for` answers `None`, `isolate` nothing, `needs_secret` false); `save`'s
  folder call for it; `pub(crate) fn agent_account(&self, id) -> Result<(String, PathBuf),
  String>` (stub: `Err`). Lane A owns the bodies afterwards.
- `app/src-tauri/src/agents/agent_account.rs` (new; `pub mod agent_account;` in `agents/mod.rs`):
  real `pub struct ConnectionEnv { pub set: Vec<(String, String)>, pub unset: Vec<String>,
  pub unset_prefixes: Vec<String> }` (`Default`, `Clone`, `Debug`, `PartialEq`); stubs with the
  final signatures, lane A's bodies:
  - `pub fn connection_env(folder: &Path, spec: &AccountSpec, owner_env: &[(String, String)])
    -> ConnectionEnv` (stub: default);
  - `pub fn command_env(env: &ConnectionEnv, owner_env: &[(String, String)]) -> Vec<(String,
    String)>` and `pub fn tab_env(env: &ConnectionEnv) -> Vec<(String, String)>`;
  - `pub fn write_fixed_config(folder: &Path, spec: &AccountSpec) -> Result<(), String>`;
  - `pub fn read_answer(spec: &StatusProbe, code: i32, out: &str) -> AccountState`;
  - `pub fn companion(row: &AgentRow, spec: &AccountSpec, found: Option<&Path>, path: &OsStr)
    -> Option<PathBuf>`;
  - `pub struct AgentAccountDeps<'a> { program: &'a Path, folder: &'a Path, spec: &'a
    AccountSpec, owner_env: &'a [(String, String)], consent: &'a dyn EditConsent, trash: &'a dyn
    Trash }` and `status_with(&AgentAccountDeps) -> AccountStatus`, `sign_in_tab_spec(&
    AgentAccountDeps) -> PtySpec`, `sign_out_with(&AgentAccountDeps, name: &str) -> SignedOut`,
    `delete_with(store: &ProfileStore, id: &str, deps: Option<&AgentAccountDeps>, consent: &dyn
    EditConsent) -> Result<bool, String>` (stubs: unknown, an empty spec, not supported, `Err`);
  - `pub struct AgentAccountRow { id, name, command, ready: bool, missing: Option<String> }`
    (camelCase) and command `agents_account_rows() -> Vec<AgentAccountRow>` (stub: empty),
    registered in `lib.rs`.
- `app/src-tauri/src/agents/account.rs` (frozen hunks, then lane A's): at the top of
  `account_auth_status`, `account_sign_in_choices`, `account_sign_in`, `account_sign_in_terminal`,
  `account_sign_out` and `delete_account`, one `if let Some(agent) = agent_connection(&app,
  &connection)` dispatch into `agent_account`'s stubs (choices: `Ok(vec![])`; `account_sign_in`:
  `Err`). `cancel_waiting`, `forget_urls`, `own_entry` and `open_tab_with` become `pub(crate)`.
- `app/src-tauri/src/agent/host.rs` (real, frozen): `start_agent(&self, req, launch, env:
  Option<&ConnectionEnv>)`; `agent_params(launch, env)` adds `"env": {name: value}`,
  `"unset": [..]`, `"unsetPrefixes": [..]` only when `Some`; the session keeps `req.profile_id`;
  `pub fn session_profile(&self, key: &str) -> Option<String>`.
- `app/src-tauri/src/agent/commands.rs`: `start_request` passes `None` (lane A fills the
  connection part).
- `app/src-tauri/src/power.rs` and `lib.rs`: `PowerState::chat_source(&self, source: Box<dyn Fn()
  -> u32 + Send + Sync>)` (stub: kept, unused); `lib.rs` passes `running_count` at setup.

## Sidecar

- `sidecar/src/acp/connection.ts` and the launch type (real, frozen): a launch's optional
  `env`, `unset` and `unsetPrefixes`; the spawn's environment is `agentEnv(env)`, then every
  `unset` name and every name beginning with an `unsetPrefixes` entry removed (case-insensitive
  on Windows, as `limits.ts`'s `same`), then `env` set. Without them the environment is exactly
  today's.

## UI

- `app/ui/src/api.ts`: `ProfileKind` adds `{ type: "agentAccount"; agent: string }`;
  `agent-types.ts`: `AgentAccountRow`. `profiles/accountApi.ts`: `agentsAccountRows()`.
- `agents/InterruptedLine.tsx`'s props: `onResume` and `onResumeAndFill` answer `void |
  Promise<unknown>`; `workspace/Workspace.tsx` and `agents/ListedSessionSlot.tsx` return the
  start's promise from their handlers (no other change).
- `demo/{main.tsx,scenes.ts}`: scene names `p14-agent-connection`, `p14-agent-guide` pointing at
  lane B's `demo/release131.ts` (a stub module the lane fills).
- `app/ui/lazy-chunks.d/`: `ProfileForm` 5, `SignInGuide` 4, `NewSessionDialog` 4; `accountApi`
  as measured. Record the first chunk and each of these at the base and after the change.

## Tests (written first, by this task's agent)

`app/src-tauri/tests/interfaces_14.rs`: `the_row_types_compile_with_no_account`;
`account_on_reads_systems`; `the_kind_serialises_as_agent_account`;
`the_default_agent_never_takes_the_kind` (`settings_for_start`, `config_dir_for`,
`account_roots`); `agent_params_carry_the_env_only_when_given`;
`a_session_keeps_its_profile`; `agents_account_rows_is_registered`.
`sidecar/tests/acp-connection-env.test.ts`: `no_env_keeps_todays_environment`;
`unset_names_and_prefixes_are_removed_then_env_set` (a fake spawn records the environment).
`app/ui/tests/interfaces-14/`: `the_kind_type_and_rows_call`; `a_resume_promise_reaches_the_line`
(Workspace's handler answers the start's promise); `the_p14_scenes_are_named`.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; `cd app/ui && npx vitest run &&
npx tsc --noEmit`; `cd sidecar && npx vitest run`; the first chunk within its 100 B share.
