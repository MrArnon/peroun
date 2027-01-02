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
  - `pub fn companion(row: &AgentRow, program: &str, found: Option<&Path>, path: &OsStr)
    -> Option<PathBuf>` (**real**, spec A8: beside `found` first, then on `path`, the row's
    Windows extension rule; lanes A and F both call it);
  - `pub struct AgentAccountDeps<'a> { program: &'a Path, folder: &'a Path, spec: &'a
    AccountSpec, owner_env: &'a [(String, String)], consent: &'a dyn EditConsent, trash: &'a dyn
    Trash }` and `status_with(&AgentAccountDeps) -> AccountStatus`, `sign_in_tab_spec(&
    AgentAccountDeps) -> PtySpec`, `sign_out_with(&AgentAccountDeps, name: &str) -> SignedOut`,
    `delete_with(store: &ProfileStore, id: &str, deps: Option<&AgentAccountDeps>, consent: &dyn
    EditConsent) -> Result<bool, String>` (stubs: unknown, an empty spec, not supported, `Err`);
  - `AgentAccountRow` and `agents_account_rows` live in `own_sign_in.rs` (below, spec O3).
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

## For the owner's rulings R6 and R7 (spec O1 to O9)

- `crates/peroun-agents/src/own.rs` (new) and `pub mod own;` in the crate root: `OwnSignIn`,
  `RowConnection` (`Clone, Copy, Debug, PartialEq, Eq`), `FOLDER_WHY` and `connection_on` real
  (spec O1); `own_sign_in(row_id)` a stub answering `None` (lane F fills the table).
- `app/src-tauri/src/agents/own_sign_in.rs` (new; `pub mod own_sign_in;` in `agents/mod.rs`):
  `AgentAccountRow` as spec O3 (camelCase); stubs with the final signatures, lane F's bodies:
  `account_rows_with(os, found, path) -> Vec<AgentAccountRow>` (empty), `own_tab_parts(row,
  own, program, os) -> Result<PtySpecParts, String>` (`Err`); commands `agents_account_rows()`
  (empty) and `agents_own_sign_in(id: String) -> Result<TerminalOpened, String>` (`Err`), both
  registered in `lib.rs`.
- UI: `agent-types.ts` `AgentAccountRow` as O3 and `ChooserFocus`; `accountApi.ts`
  `agentsAccountRows()` and `agentsOwnSignIn(id)`; `AccountSignInProps` gains `place: "row" |
  "card" | "form"`, `own?: string`, `focus?: ChooserFocus`, `onNewConnection?: (agent: string) =>
  void` (the type hunk only; lane E owns the file's body); `GuideProps` gains `own?: { step:
  string | null }` (the type hunk only).
- Demo: scene names `p14-sign-in-chooser`, and `p14-agent-guide` moved, pointing at
  `demo/release131Chooser.ts` (a stub module lane E fills); `p14-side-by-side` in lane B's
  `demo/release131.ts`.
- `app/ui/lazy-chunks.d/`: `SignInChooser` 4 (new), `AccountSignIn` 5, `ProfileForm` 6. The
  chooser is imported only from lazy files, so the first chunk takes nothing from it.
- The sidecar layer of spec O6 (below): no code change is expected; a failure is a bug in the
  plumbing above, fixed here.

## Tests (written first, by this task's agent)

`app/src-tauri/tests/interfaces_14.rs`: `the_row_types_compile_with_no_account`;
`account_on_reads_systems`; `the_kind_serialises_as_agent_account`;
`the_default_agent_never_takes_the_kind` (`settings_for_start`, `config_dir_for`,
`account_roots`); `agent_params_carry_the_env_only_when_given`;
`a_session_keeps_its_profile`; `agents_account_rows_is_registered`.
`sidecar/tests/acp-connection-env.test.ts`: `no_env_keeps_todays_environment`;
`unset_names_and_prefixes_are_removed_then_env_set` (a fake spawn records the environment).
`sidecar/tests/agents-side-by-side.test.ts` (spec O6, sidecar layer):
`four_sessions_run_at_once_each_with_its_own_env`; `two_connections_of_one_agent_stay_apart`;
`a_later_session_gets_no_connection_variable`.
`app/src-tauri/tests/interfaces_14.rs` also: `connection_on_answers_the_kinds` (a fake row with a
spec on Linux is `Folder`, on Windows none; a row with an `OwnSignIn` fixture is `Own`);
`the_companion_is_found_beside_the_row_first` (fake programs in temporary folders);
`agents_own_sign_in_is_registered`.
`app/ui/tests/interfaces-14/`: `the_kind_type_and_rows_call`; `the_own_sign_in_call`;
`the_chooser_is_not_in_the_first_chunk` (no first-chunk module imports `SignInChooser`);
`a_resume_promise_reaches_the_line` (Workspace's handler answers the start's promise);
`the_p14_scenes_are_named`.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; `cd app/ui && npx vitest run &&
npx tsc --noEmit`; `cd sidecar && npx vitest run`; the first chunk within its 100 B share.
