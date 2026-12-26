---
id: P6-T07
title: "Agent table, settings and consent"
plan: plan-6-other-providers
status: todo
depends_on: [P6-T02]
test_commit: null
feat_commit: null
---

# P6-T07: Agent table, settings and consent

Lane B, first. Plan: `docs/plans/plan-6-other-providers.md`; spec Sections 1, 2 and 10. Which
programs may run as agents, how the owner picks or adds them, and the consent before the first
start, all decided in the core.

## Files

- Modify: `crates/peroun-agents/src/{table,rows,settings,custom,resolve}.rs` (the stubs),
  `app/src-tauri/src/agents/{settings,consent}.rs` (the stubs)
- Tests: new `crates/peroun-agents/tests/{table,settings,custom,resolve}.rs`,
  `app/src-tauri/tests/agents_settings.rs`
- Changelog: none (P6-T12 describes Settings → Agents)

## Behaviour

- **Rows.** `rows()` answers the eight rows in this order, as P6-S1's E1 confirmed them (its
  ruling replaces any cell below, and a row it moved to Plan 6b is left out):

  | `id` | `programs` | `args` | `hint` | `licence` |
  | --- | --- | --- | --- | --- |
  | `codex-acp` | `codex-acp` | none | `npm install -g @agentclientprotocol/codex-acp@2.14.0` | `Apache-2.0` |
  | `gemini` | `gemini` | `--acp` | `npm install -g @google/gemini-cli@0.73.0` | `Apache-2.0` |
  | `copilot` | `copilot` | `--acp`, `--stdio` | `npm install -g @github/copilot@1.0.125` | `Proprietary (its makers' licence and terms)` |
  | `opencode` | `opencode` | `acp` | `npm install -g opencode-ai@1.19.6` | `MIT` |
  | `goose` | `goose` | `acp` | the command E1 records | `Apache-2.0` |
  | `qwen` | `qwen` | `--acp` | `npm install -g @qwen-code/qwen-code@0.29.9` | `Apache-2.0` |
  | `vibe-acp` | `vibe-acp` | none | `uv tool install mistral-vibe==<E1's version>` | `Apache-2.0` |
  | `kimi` | `kimi` | `acp` | `uv tool install kimi-cli==<E1's version>` | E1's reading |

  `row(id)` finds one; `command(row)` is the first program and the arguments joined by spaces
  (`gemini --acp`); `find(row, path, pathext)` is `peroun_paths::find_program(row.programs, …)`.
- **The settings file.** `AgentSettings::load(folder)` reads `folder/agents.json` only up to
  `MAX_SETTINGS_BYTES` (a larger file is treated as damaged); a missing file is the default with
  no notice; a damaged one (too large, not JSON, wrong shape, more than `MAX_CUSTOM` custom agents
  or `MAX_CONSENTED` consented paths) is renamed to `agents.json.bad` (replacing an older one) and
  answers the default with the notice "Agent settings could not be read; they were kept as
  agents.json.bad and reset". `save(folder)` writes pretty JSON through a temporary file in the
  same folder and a rename, and leaves no temporary file when it fails.
- **Consent.** `is_consented(program)` canonicalises `program` and compares with the kept
  canonical paths; a program that does not exist is never consented. `consent(program)` adds its
  canonical path; past `MAX_CONSENTED` it answers "Too many agent programs are allowed; forget one
  in Settings → Agents". `forget(program)` removes it.
- **Custom agents.** `validate_custom(name, args)`: the name 1 to 100 characters with no control
  character, at most 32 arguments, each at most 1,024 characters with no NUL, CR or LF; each
  failure has its own line. `add_custom` also needs an absolute program that is an executable
  regular file (as `find_program` checks one), answers the id `custom-<n>` with the smallest unused
  `n` from 1, and refuses a 33rd. `update_custom` keeps the program; `remove_custom` also drops the
  program's choice entries, not its consent.
- **Resolving.** `resolve(s, id, path, pathext)`: a row id uses the chosen program when it is
  still an executable file, else `find`; none found answers `NotFound { hint }`; a custom id uses
  its program, `NotFound { hint: "" }` when it is gone; then `Ready(launch)` when the program is
  consented, else `NeedsConsent(launch)`; any other id answers `Unknown`. A launch's `name` is the
  row's command or the custom agent's name; its `args` the row's or the custom agent's.
- **`infos`.** The rows in order, then the custom agents in id order, each an `AgentInfo`:
  `found` the resolved program's path as text or `null`, `chosen` the chosen path or `null`,
  `hint` the row's hint (`null` for custom agents), `licence` the row's (`null` for custom),
  `custom`, and `consented` for the resolved program.
- **Commands** (`app/src-tauri/src/agents/settings.rs`, each taking `AgentsState` and
  `&dyn AgentConsent`; the native consent of `agents/consent.rs` shows the spec's dialogs through
  the dialog plugin with "Start"/"Cancel", "Add"/"Cancel" and "Save"/"Cancel", and the core's file
  dialog for programs):
  - `agents_list` answers `AgentList { agents, notice }`: `infos` with the login-shell `PATH` and
    `PATHEXT` (P2-T02), and the settings notice of `AgentsState.notice`, taken, so only the first
    call after a reset carries it.
  - `agents_pick_program(id)` (rows only) opens the file dialog, keeps the canonical path as the
    row's choice, saves, answers it, or `null` when cancelled.
  - `agents_clear_program(id)` drops the choice and saves.
  - `agents_add_custom(name, args)` validates first, then the file dialog, then `ask_add` with the
    full command line (the program's path and the arguments, each quoted when it holds a space),
    then saves and answers the new `AgentInfo`; a cancel at either dialog answers `null` and
    changes nothing.
  - `agents_update_custom(id, name, args)` validates, asks `ask_add` with `editing`, saves,
    answers the `AgentInfo`; `null` when cancelled.
  - `agents_remove_custom(id)` and `agents_forget(id)` (the resolved program's consent) save.
  - `ensure_consent(state, launch, consent) -> Result<(), String>` (for P6-T08 and P6-T09): when
    the program is not consented, `ask_start(command, program)`; "Start" consents and saves; a
    cancel answers "The agent was not started".

## Interfaces

As P6-T02 states them for `peroun-agents`, `AgentsState`, `AgentConsent`, `AgentInfo` and
`AgentList`, plus, in `app/src-tauri/src/agents/settings.rs`:

```rust
pub fn agents_list(state: &AgentsState, path: &OsStr, pathext: Option<&OsStr>) -> AgentList;
pub fn pick_program(state: &AgentsState, consent: &dyn AgentConsent, id: &str)
    -> Result<Option<String>, String>;
pub fn clear_program(state: &AgentsState, id: &str) -> Result<(), String>;
pub fn add_custom(state: &AgentsState, consent: &dyn AgentConsent, name: String,
    args: Vec<String>, path: &OsStr, pathext: Option<&OsStr>) -> Result<Option<AgentInfo>, String>;
pub fn update_custom(state: &AgentsState, consent: &dyn AgentConsent, id: &str, name: String,
    args: Vec<String>, path: &OsStr, pathext: Option<&OsStr>) -> Result<Option<AgentInfo>, String>;
pub fn remove_custom(state: &AgentsState, id: &str) -> Result<(), String>;
pub fn forget(state: &AgentsState, id: &str, path: &OsStr, pathext: Option<&OsStr>)
    -> Result<(), String>;
pub fn ensure_consent(state: &AgentsState, launch: &Launch, consent: &dyn AgentConsent)
    -> Result<(), String>;
```

The `#[tauri::command]` functions call these with the native consent and the login-shell
environment; tests call these with a fake `AgentConsent` that records its calls and answers as
told.

## Tests

`crates/peroun-agents/tests/` (with programs the tests write into temporary folders):

- `rows_are_in_order_with_their_licences`: ids in the table's order, each with a licence and a
  hint that is one command.
- `row_ids_are_their_first_word`: each id is its first program's name; `command` joins arguments.
- `programs_are_found_on_the_path_in_order`: `find` takes the first folder holding the program.
- `chosen_programs_replace_the_found_one`: a chosen executable wins; a chosen file that is gone
  falls back to `find`.
- `settings_round_trip`: chosen, custom and consented survive `save` and `load`.
- `settings_are_read_only_up_to_the_limit`: a file of `MAX_SETTINGS_BYTES + 1` bytes is damaged.
- `bad_settings_are_kept_aside`: invalid JSON, a wrong shape and 33 custom agents become
  `agents.json.bad`, the default and the notice.
- `settings_are_written_atomically`: a save into a read-only folder fails and leaves the old file
  and no temporary file (Unix).
- `custom_names_and_args_are_validated`: each failure of the rule, and the boundaries (100 and 101
  characters, 32 and 33 arguments, 1,024 and 1,025 characters).
- `custom_agents_are_capped`: the 33rd is refused; ids reuse the smallest free number.
- `consent_is_per_canonical_path`: a program consented through a symbolic link is consented by its
  target, and a missing program never is.
- `a_new_path_asks_again`: another install of the same name is not consented.
- `forget_drops_consent`: after `forget`, `resolve` answers `NeedsConsent`.
- `resolve_answers`: `Ready`, `NeedsConsent`, `NotFound` with the hint, `NotFound` for a gone
  custom program, and `Unknown`.

`app/src-tauri/tests/agents_settings.rs`, with a fake `AgentConsent`:

- `agents_list_shapes`: rows then custom agents, `found`, `chosen`, `consented`, and the notice
  only on the first call.
- `add_custom_confirms_the_command_line`: the fake's `ask_add` receives the program's path and the
  arguments, a space-holding one quoted; "Add" saves it.
- `custom_programs_come_from_the_dialog`: the program is the fake's `pick_program` answer; no
  argument of the command carries a path.
- `cancelled_dialogs_change_nothing`: a cancel at the file dialog or at `ask_add` answers `null`
  and leaves `agents.json` unchanged.
- `agents_dto_shapes`: `AgentInfo` and `AgentList` serialise in camel case.

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commit `feat(P6-T07): …`; review; set this task `done`.
