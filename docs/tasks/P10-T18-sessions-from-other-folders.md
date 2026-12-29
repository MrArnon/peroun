---
id: P10-T18
title: "Sessions from other folders"
plan: plan-10-release-1-1
status: todo
depends_on: [P10-T02]
test_commit: null
feat_commit: null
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
  `xtask/src/agent_tests.rs`, `app/src-tauri/src/session_folders.rs`,
  `app/ui/src/{grouping,groupPrefs}.ts`, `app/ui/src/SessionSidebar.tsx`
- Tests: new `crates/peroun-test-tools/tests/agent_env.rs`, `xtask/tests/agent_tests.rs`,
  `app/src-tauri/tests/session_folders.rs`, `app/ui/tests/p10-sessions/**`
- Changelog: `changelog.d/other-folders.changed.md`

## Behaviour

- **`isolated_agent_env(root)`** answers the variables `HOME`, `USERPROFILE`, `CLAUDE_CONFIG_DIR`,
  `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME`, `APPDATA` and `LOCALAPPDATA`, each a folder
  it makes under `root`; it panics when `root` lies inside the real home or the real agent config
  folder (`peroun_paths::claude_home`), as `e2e_composer.rs` checks today. `e2e_agent.rs` passes
  them to every agent it starts (the host's `with_env`); its tests that need a real model read
  `PEROUN_E2E_API_KEY`, pass it as the agent's key variable in that environment, and are skipped
  with a line saying why when it is unset; the gateway tests keep their local fake.
- **`agent_tests::check()`** (in `cargo xtask check`): every file under `app/src-tauri/tests`,
  `sidecar/tests` and `crates/*/tests` that starts an agent (it names `SidecarSpec`, `find_claude`,
  `pathToClaudeCodeExecutable` or the agent library's `query(`) also calls `isolated_agent_env` or
  the sidecar tests' isolating helper (named by the sidecar's test helper file); a file that does
  not fails the gate with its path and the rule.
- **Folder states** (`session_folders_state(cwds)`): at most `SESSION_FOLDERS_MAX` folders a call
  (the rest answer `elsewhere`); each answers `known` (a known folder or inside one, after links),
  `temporary` (inside `std::env::temp_dir()`, `/tmp`, `/private/tmp`, `/var/tmp`,
  `/private/var/folders`, or on Windows `%TEMP%` and `%LOCALAPPDATA%\Temp`), `gone` (no such
  folder), or `elsewhere`. Nothing is created, written or deleted.
- **Groups** (`groupSessions(rows, pinned, states)`): rows whose folder is not `known`, and rows
  without a folder, go to the group keyed `"(no folder)"` (the 0.4.0 key, so stored prefs match),
  labelled "Other folders", always after the known folders' groups, collapsed unless the owner
  opened it, its rows by last use, each showing its folder's last name with the full path as its
  tooltip; pinned rows stay in "Pinned". The sidebar asks the states once per list load for the
  distinct folders, and groups as today until they answer.
- **Hide**: a row's menu "Hide from the list"; the "Other folders" header's "Hide all"; hidden ids
  kept in the page's storage (`peroun.hiddenSessions`, at most `HIDDEN_SESSIONS_MAX`, the oldest
  dropped; a storage that throws keeps nothing); "Show hidden sessions (N)" at the list's end shows
  them, each with "Show in the list". Hiding never deletes or changes a file.
- Budgets: the first chunk grows by at most 100 B.

## Interfaces

```ts
export const sessionFoldersState: (cwds: string[]) =>
  Promise<Record<string, "known" | "temporary" | "gone" | "elsewhere">>;   // api.ts (P10-T02)
export function groupSessions(rows: SessionRow[], pinned?: ReadonlySet<string>,
  states?: ReadonlyMap<string, FolderState>): Group[];
export const SESSION_FOLDERS_MAX = 2_000, HIDDEN_SESSIONS_MAX = 5_000;     // P10-T02
```

```rust
pub fn isolated_agent_env(root: &Path) -> Vec<(String, PathBuf)>;          // peroun-test-tools
pub fn folder_state(cwd: &str, known: &[PathBuf], temp_roots: &[PathBuf]) -> FolderState;
pub fn check(root: &Path) -> Result<(), String>;                           // xtask agent_tests
```

## Tests

- `crates/peroun-test-tools/tests/agent_env.rs`: `agent_env_stays_under_its_root`,
  `agent_env_refuses_the_real_home` (a root inside a fake real home given to the check).
- `xtask/tests/agent_tests.rs`: `agent_tests_are_isolated` (a synthetic tree with one isolated and
  one bare agent test: the bare one is named), `real_model_tests_need_the_key_variable` (the
  `e2e_agent.rs` rule over its source).
- `app/src-tauri/tests/session_folders.rs`: `folder_states_are_known_temporary_gone_or_elsewhere`,
  `folder_states_are_capped` (2,000 and 2,001).
- `app/ui/tests/p10-sessions/`: `other_folders_group_collects_the_rest`,
  `other_folders_sit_below_and_start_collapsed`, `old_no_folder_prefs_still_match`,
  `pinned_sessions_stay_pinned`, `a_session_hides_and_shows_again`, `hide_all_hides_the_group`,
  `hidden_sessions_are_capped` (5,000 and 5,001), `nothing_is_deleted` (no delete or write call
  reaches the mocked core).

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T18)`.
- [ ] Implementer until green; `cargo xtask check`; `feat(P10-T18)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.
