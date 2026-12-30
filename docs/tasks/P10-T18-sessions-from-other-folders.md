---
id: P10-T18
title: "Sessions from other folders"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T02]
test_commit: 44a5e84cc7ff9b19646b669dedc19f1ad70531da
feat_commit: dfadb9499160b4fca55b5e49765e2c1c6a8df15d
---

# P10-T18: Sessions from other folders

Lane L. Spec: Goal 19, Research R13, Section 18, Decisions 43 to 45 and 48. The owner's report:
groups they do not recognise ("PEROUN-E2E-…", "TMP", "WEB" and similar) in the session list. The
134 test-session folders are already in the Trash (the controller, 2026-12-29); this task keeps it
from happening again and makes the rest readable. Every name in its tests is synthetic.

## What the code does today

`app/src-tauri/tests/e2e_agent.rs` starts the installed agent with the user's own home and
settings, in scratch folders named `peroun-e2e-*`, so its runs wrote into the real agent history.
The session list groups every indexed session by its folder's last segment, whatever the folder.

## Files

- Modify: `crates/peroun-test-tools/src/agent_env.rs`, `app/src-tauri/tests/e2e_agent.rs`,
  `app/ui/src/workspace/session-menu/**`, new `app/ui/src/workspace/otherFolders.tsx`, new
  `sidecar/tests/helpers/isolated-env.ts`,
  `xtask/src/agent_tests.rs`, `app/src-tauri/src/session_folders.rs`,
  `app/ui/src/{grouping,groupPrefs}.ts`, `app/ui/src/SessionSidebar.tsx`
- Tests: new `crates/peroun-test-tools/tests/agent_env.rs`, `xtask/tests/agent_tests.rs`,
  `app/src-tauri/tests/session_folders.rs`, `app/ui/tests/p10-sessions/**`
- Changelog: `changelog.d/other-folders.changed.md`

## Behaviour

- **`isolated_agent_env_in(root, real_home, real_agent_dir)`** (the public
  `isolated_agent_env(root)` calls it with the real values) answers `HOME`, `USERPROFILE`,
  `HOMEDRIVE`, `HOMEPATH`, `CLAUDE_CONFIG_DIR`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`,
  `XDG_STATE_HOME`, `APPDATA` and `LOCALAPPDATA`, each a folder it makes under `root`, a made-up key
  in the agent's key variable, and the keychain switch P10-S1 E4 named, if any; it panics when
  `root` lies inside `real_home` or `real_agent_dir`. `e2e_agent.rs` passes them to every agent it
  starts (the host's `with_env`), first checks that the agent reports not signed in with the
  made-up key, and its real-model tests read `PEROUN_E2E_API_KEY` (skipped, with a line, when
  unset); the gateway tests keep their local fake. The sidecar gets the same rule in
  `sidecar/tests/helpers/isolated-env.ts` (`isolatedAgentEnv`).
- **`agent_tests::check()`** (in `cargo xtask check`): every file under `app/src-tauri/tests`,
  `sidecar/tests` and `crates/*/tests` that starts an agent (it names `SidecarSpec`, `find_claude`
  or `pathToClaudeCodeExecutable`, or imports the agent library without mocking it; `query(` alone
  is not a marker) also calls `isolated_agent_env` or `isolatedAgentEnv`; a file that does not
  fails the gate with its path and the rule.
- **Folder states** (`session_folders_state()`, spec, Amendments from the design review, A38):
  the core reads the distinct `projectCwd ?? cwd` of its index (at most `SESSION_FOLDERS_MAX`, the
  rest `elsewhere`) and answers `known` (a known folder or inside one, compared lexically after
  normalising) or `temporary` (inside `std::env::temp_dir()`, `/tmp`, `/private/tmp`, `/var/tmp`,
  `/var/folders`, `/private/var/folders`, or on Windows `%TEMP%` and `%LOCALAPPDATA%\Temp`, without
  case) without touching the disk; a UNC, device or automount path (`/net/…`) is `elsewhere`
  untouched; only a local absolute path is checked for existence (`gone` when missing, else
  `elsewhere`). Nothing is created, written or deleted.
- **Groups** (`groupSessions(rows, pinned, states)`): keyed by `projectCwd ?? cwd`, the folder the
  session started in (A37); rows whose folder is not `known`, and rows
  without a folder, go to the group keyed `"(no folder)"` (the 0.4.0 key, so stored prefs match),
  labelled "Other folders", always after the known folders' groups, collapsed unless the owner
  opened it, its rows by last use, each showing its folder's last name with the full path as its
  tooltip; pinned rows stay in "Pinned". The sidebar asks the states once per list load for the
  distinct folders, and groups as today until they answer.
- **Hide** (in `workspace/session-menu/**` and the lazy `workspace/otherFolders.tsx`): a row's menu
  "Hide from the list"; the "Other folders" header's "Hide all"; hidden ids
  kept in the page's storage (`peroun.hiddenSessions`, at most `HIDDEN_SESSIONS_MAX`, the oldest
  dropped; a storage that throws keeps nothing); "Show hidden sessions (N)" at the list's end shows
  them, each with "Show in the list". Hiding never deletes or changes a file.
- Budgets: the first chunk grows by at most 100 B.

## Interfaces

```ts
export const sessionFoldersState: () =>
  Promise<Record<string, "known" | "temporary" | "gone" | "elsewhere">>;
                                          // workspace/sessionFoldersApi.ts (P10-T02)
export function groupSessions(rows: SessionRow[], pinned?: ReadonlySet<string>,
  states?: ReadonlyMap<string, FolderState>): Group[];
export const SESSION_FOLDERS_MAX = 2_000, HIDDEN_SESSIONS_MAX = 5_000;     // P10-T02
```

```rust
pub fn isolated_agent_env(root: &Path) -> Vec<(String, OsString)>;         // peroun-test-tools
pub fn isolated_agent_env_in(root: &Path, real_home: &Path, real_agent_dir: &Path)
    -> Vec<(String, OsString)>;
pub fn folder_state(cwd: &str, known: &[PathBuf], temp_roots: &[PathBuf]) -> FolderState;
// the IPC command reads the index and calls this; `exists` is the only file system access
pub fn session_folders_state_with(cwds: impl IntoIterator<Item = String>, known: &[PathBuf],
    temp_roots: &[PathBuf], exists: &dyn Fn(&Path) -> bool) -> HashMap<String, FolderState>;
pub fn check(root: &Path) -> Result<(), String>;                           // xtask agent_tests
```

## Tests

- `crates/peroun-test-tools/tests/agent_env.rs`: `agent_env_stays_under_its_root`,
  `agent_env_refuses_the_real_home` (through `isolated_agent_env_in` with a fake real home),
  `agent_env_sets_the_home_and_key_variables`.
- `xtask/tests/agent_tests.rs`: `agent_tests_are_isolated` (a synthetic tree with one isolated and
  one bare agent test: the bare one is named), `real_model_tests_need_the_key_variable` (the
  `e2e_agent.rs` rule over its source).
- `app/src-tauri/tests/session_folders.rs`, each through `session_folders_state_with`:
  `folder_states_are_known_temporary_gone_or_elsewhere` (`gone` from a fake `exists`),
  `folder_states_are_capped` (2,000 and 2,001 folders), `remote_folders_are_never_touched` (a
  recording `exists` never called for them), `temporary_roots_match_without_case_on_windows`.
- `app/ui/tests/p10-sessions/`: `groups_use_the_folder_the_session_started_in`,
  `other_folders_group_collects_the_rest`,
  `other_folders_sit_below_and_start_collapsed`, `old_no_folder_prefs_still_match`,
  `pinned_sessions_stay_pinned`, `a_session_hides_and_shows_again`, `hide_all_hides_the_group`,
  `hidden_sessions_are_capped` (5,000 and 5,001), `nothing_is_deleted` (no delete or write call
  reaches the mocked core).

## Record

- **First chunk.** By the gate's measure (`xtask::budget`'s encoder): 167,494 B at the base,
  167,772 B with this task, +278 B, within the lane's 300 B allowance (controller ruling R18,
  after the trims); the folder grouping and the states' lazy loader alone take about 136 B.
- **Known limits.** On macOS a folder under `/Volumes/` is never checked for existence, since the
  path cannot tell a network share from a local disk: a missing folder on an external disk reads
  `elsewhere`, not `gone`, and lands in the same group. The known folders are the index's local
  project folders, at most `SESSION_FOLDERS_MAX` of them, each resolved on disk as the other
  features do, plus the folders of open sessions; remote and mounted project folders are never
  resolved. The index is read a page at a time, no further than one page past
  `SESSION_FOLDERS_MAX` folders, and folders after that are answered as not known.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T18)`.
- [ ] Implementer until green; `cargo xtask check`; `feat(P10-T18)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.

## From P10-S1

P10-S1's rulings (spec, Amendments from P10-S1) hold over the passages above.

- **The isolation check (P6).** With the made-up key the agent reports `loggedIn: true`,
  `authMethod: "api_key"`, `apiKeySource: "ANTHROPIC_API_KEY"`: the setup checks that and that
  `configDirectory` is the temporary folder. `isolated_agent_env_in` also sets
  `CLAUDE_SECURESTORAGE_CONFIG_DIR` to the temporary config folder.
