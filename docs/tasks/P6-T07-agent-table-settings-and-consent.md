---
id: P6-T07
title: "Agent table, settings and consent"
plan: plan-6-other-providers
status: done
depends_on: [P6-T02]
test_commit: 870319921f23f58155349982f0a8ca4f62aaa4d2
feat_commit: c489c64a48d42491398494021ff7935b9bc50060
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

- **Rows.** `rows()` answers the seven rows in this order, as P6-S1's E1 confirmed them (`goose
  acp` moved to Plan 6b; `kimi` is installed with `npm` and is MIT):

  | `id` | `programs` | `args` | `hint` | `licence` |
  | --- | --- | --- | --- | --- |
  | `codex-acp` | `codex-acp` | none | `npm` | `Apache-2.0` |
  | `gemini` | `gemini` | `--acp` | `npm` | `Apache-2.0` |
  | `copilot` | `copilot` | `--acp`, `--stdio` | `npm` | `Proprietary (its makers' licence and terms)` |
  | `opencode` | `opencode` | `acp` | `npm` | `MIT` |
  | `qwen` | `qwen` | `--acp` | `npm` | `Apache-2.0` |
  | `vibe-acp` | `vibe-acp` | none | `uv` | `Apache-2.0` |
  | `kimi` | `kimi` | `acp` | `npm` | `MIT` |

  The hint is the tool that installs the program, never a package name (spec Decision 53).
  `row(id)` finds one; `command(row)` is the first program and the arguments joined by spaces
  (`gemini --acp`); `find(row, path, pathext)` is `peroun_paths::find_program(row.programs, …)`.
  On Windows every caller passes `AGENT_PATHEXT` (`.COM;.EXE;.BAT;.CMD`) as `pathext`, never the
  environment's `PATHEXT`, and the search takes only names with one of those extensions
  (`peroun_paths::find_program_as`), never a bare name (spec amendment 13).
- **The settings file.** `AgentSettings::load(folder)` reads `folder/agents.json` only up to
  `MAX_SETTINGS_BYTES` (a larger file is treated as damaged); a missing file is the default with
  no notice; a damaged one (too large, not JSON, wrong shape, more than `MAX_CUSTOM` custom agents
  or `MAX_CONSENTED` consented paths) is renamed to `agents.json.bad` (replacing an older one) and
  answers the default with the notice "Agent settings could not be read; they were kept as
  agents.json.bad and reset". `save(folder)` writes pretty JSON through a temporary file in the
  same folder and a rename, and leaves no temporary file when it fails. Loading also checks each
  custom agent as the dialogs do (`validate_custom`, `program_refusal`), each chosen path's
  `program_refusal` and unique `custom-<n>` ids; a failure is a damaged file. `save` never
  replaces a file that could not be read or does not parse (spec amendment 14).
- **Paths.** `canonical(program)` is `dunce::canonicalize`, so on Windows it answers the plain
  form (no `\\?\`) where one exists; `None` when the program is missing. A program is kept and
  launched as given (a found path, or a chosen or custom path in the plain form the owner picked,
  a link kept as a link); its canonical form is used only for consent, so a changed link target
  asks again (spec amendment 17).
- **Consent.** `is_consented(program)` compares `canonical(program)` with the kept canonical
  paths; a program that does not exist is never consented. `consent(program)` adds its canonical
  path; past `MAX_CONSENTED` it answers "Too many agent programs are allowed; forget one in
  Settings → Agents". `forget(program)` removes it.
- **Hidden characters.** `has_hidden(text)` is true for any `char::is_control` character and any
  `peroun_cli::text::is_invisible_format` one (bidirectional controls, zero-width characters, the
  byte order mark).
- **Custom agents.** `validate_custom(name, args)`: the name 1 to `MAX_CUSTOM_NAME_CHARS`
  characters, at most `MAX_CUSTOM_ARGS` arguments of at most `MAX_CUSTOM_ARG_CHARS` characters,
  and neither holding a hidden character (`has_hidden`);
  each failure has its own line ("The name holds a hidden or control character", and so on).
  `add_custom` also needs an absolute program that is an executable regular file (as
  `find_program` checks one), refuses a 33rd, and answers the id `custom-<next_custom + 1>`,
  raising `next_custom`, so an id is never handed out twice, even after a removal.
  `update_custom` keeps the program; `remove_custom` also drops the program's choice entries, not
  its consent.
- **Resolving.** `resolve(s, id, path, pathext)`: a row id uses the chosen program when it is
  still an executable file, else `find`; none found answers `NotFound { hint }`; a custom id uses
  its program, `NotFound { hint: "" }` when it is gone; a program whose path is not valid Unicode
  or `has_hidden` answers `Refused { reason: "This program's path holds hidden characters" }`,
  and one starting with `\\` or `//` answers `Refused { reason: "This program is not on this
  computer" }` before anything touches the path (`program_refusal`, below);
  then `Ready(launch)` when the program is consented, else `NeedsConsent(launch)`; any other id
  answers `Unknown`. A launch's `name` is the row's command or the custom agent's name; its `args`
  the row's or the custom agent's.
- **`infos`.** The rows in order, then the custom agents in id order, each an `AgentInfo`:
  `found` the resolved program's path as text or `null`, `chosen` the chosen path or `null`,
  `hint` the row's hint (`null` for custom agents), `licence` the row's (`null` for custom),
  `custom`, and `consented` for the resolved program.
- **The dialogs' text** (`agents/consent.rs`, pure functions the native consent calls):
  `command_line(program, args)` joins the program's path and the arguments with spaces, each
  word exactly as it runs, in double quotes when it is empty or holds whitespace, nothing removed
  (validation and `Refused` already ruled out hidden characters). `start_text(command, program,
  launch)` is the spec's start dialog with "Program: <program>" and, when `launch` differs,
  "Started as: <launch>", and the buttons "Start" and "Cancel". `add_text(command_line, editing,
  secret)` is "Add this agent? Peroun will start this program:" and the command line, plus, with
  `secret`, the spec's warning, and "Add" or "Save" with "Cancel".
- **Commands** (`app/src-tauri/src/agents/settings.rs`, each taking `AgentsState` and
  `&dyn AgentConsent`; `NativeConsent` of `agents/consent.rs` shows those texts through the
  dialog plugin, and the core's file dialog for programs):
  - `agents_list` answers `AgentList { agents, notice }`: `infos` with the login-shell `PATH` and
    `AGENT_PATHEXT` on Windows (P2-T02), and the settings notice of `AgentsState.notice`, taken,
    so only the first call after a reset carries it.
  - `agents_pick_program(id)` (rows only) opens the file dialog, refuses a path that
    `program_refusal` refuses with its line before `canonical` touches it, keeps the path in its
    plain form as the row's choice, saves, answers it, or `null` when cancelled.
  - `agents_clear_program(id)` drops the choice and saves.
  - `agents_add_custom(name, args)` validates first, then the file dialog, refuses a program
    that `program_refusal` refuses (before `ask_add`, so the dialog never shows a reordered or
    network path), then `ask_add` with
    `command_line(program, args)` and `secret` true when `peroun_cli::mcp::redact_args(&args)`
    differs from `args`, then saves and answers the new `AgentInfo`; a cancel at either dialog
    answers `null` and changes nothing.
  - `agents_update_custom(id, name, args)` validates, asks `ask_add` with `editing` and the same
    `secret` rule, saves, answers the `AgentInfo`; `null` when cancelled.
  - `agents_remove_custom(id)` is `remove_custom_in(state, index, id)` with
    `AppState::index_path()`, then the sidebar's refresh event: it saves, then calls
    `agents::history::forget_in(index, id)` (lane C's; P6-T02's stub until lane C merges; nothing
    without an index), so the agent's listed sessions go with it; P6-T13 tests this function.
    `agents_forget(id)` (the resolved program's consent) saves.
  - `ensure_consent(state, launch, consent) -> Result<(), String>` (for P6-T08 and P6-T09): when
    the program is not consented, `ask_start(command, canonical(program), program)`, where
    `command` is `command(row)` for a row's launch and `command_line(program, args)` for a custom
    agent's (never the owner's name for it); "Start" consents and saves; a cancel answers "The
    agent was not started".
  - Threads: every command that shows a dialog (`agents_pick_program`, `agents_add_custom`,
    `agents_update_custom`) is `async` and runs its body with `tauri::async_runtime::spawn_blocking`,
    as `ipc.rs` does, so no dialog blocks the main thread.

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
pub fn remove_custom(state: &AgentsState, id: &str,
    forget: impl FnOnce(&str) -> Result<(), String>) -> Result<(), String>;
pub fn remove_custom_in(state: &AgentsState, index: Option<&Path>, id: &str)
    -> Result<(), String>;   // remove_custom with forget_in; the command's body
// crates/peroun-agents (custom.rs)
pub fn program_refusal(program: &Path) -> Option<&'static str>;   // hidden characters, \\ or //
pub fn forget(state: &AgentsState, id: &str, path: &OsStr, pathext: Option<&OsStr>)
    -> Result<(), String>;
pub fn ensure_consent(state: &AgentsState, launch: &Launch, consent: &dyn AgentConsent)
    -> Result<(), String>;
// app/src-tauri/src/agents/consent.rs
pub fn command_line(program: &Path, args: &[String]) -> String;
pub fn start_text(command: &str, program: &Path, launch: &Path) -> (String, String, String);
pub fn add_text(command_line: &str, editing: bool, secret: bool) -> (String, String, String);
pub const SECRET_WARNING: &str = "An argument looks like a secret. It will be kept in clear in \
    Peroun's agent settings and passed on the agent's command line; the agent's own \
    configuration is a safer place for it.";
// crates/peroun-agents (table.rs), from P6-T02
pub const AGENT_PATHEXT: &str = ".COM;.EXE;.BAT;.CMD";
```

`(title, body, confirm)` as `extensions::consent::consent_text` answers them.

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
- `custom_agents_are_capped`: the 33rd is refused.
- `custom_ids_are_never_reused`: add `custom-1` and `custom-2`, remove `custom-2`, add again:
  `custom-3`; after a save and a load the counter holds.
- `hidden_characters_are_refused`: U+202E and U+200B in a name, in an argument, a tab in an
  argument, and a program path holding U+202E (`resolve` answers `Refused`) are each refused
  with their line; U+00E9 and a space are accepted.
- `consent_is_per_canonical_path`: a program consented through a symbolic link is consented by its
  target, and a missing program never is; `canonical` of a Windows program answers no `\\?\`
  prefix (Windows runner).
- `a_new_path_asks_again`: another install of the same name is not consented.
- `forget_drops_consent`: after `forget`, `resolve` answers `NeedsConsent`.
- `resolve_answers`: `Ready`, `NeedsConsent`, `NotFound` with the hint, `NotFound` for a gone
  custom program, and `Unknown`.

`app/src-tauri/tests/agents_settings.rs`, with a fake `AgentConsent`:

- `agents_list_shapes`: rows then custom agents, `found`, `chosen`, `consented`, and the notice
  only on the first call.
- `add_custom_confirms_the_command_line`: the fake's `ask_add` receives the program's path and the
  arguments, a space-holding one and an empty one quoted, two spaces inside an argument kept;
  "Add" saves it.
- `secret_arguments_are_warned`: `--api-key sk-abcdefghijklmnop` gives `secret` true and
  `add_text`'s body ends with `SECRET_WARNING`; `--verbose` gives `secret` false.
- `the_start_dialog_shows_the_recorded_path`: `ensure_consent` for a program reached through a
  symbolic link passes its canonical target as `program` and the link as `launch`; `start_text`
  then shows both lines.
- `removing_a_custom_agent_forgets_its_sessions`: `remove_custom` calls its `forget` step with
  the id once, after the save.
- `consent_names_the_command_that_runs`: `ensure_consent` for a row's launch passes
  `gemini --acp` as `command`; for a custom agent named "My agent" it passes
  `command_line(program, args)`, and "My agent" appears nowhere in the fake's call.
- `network_and_hidden_program_paths_are_refused_early`: a pick answered with `\\host\share\a.exe`,
  `//host/a` or a path holding U+202E is refused with its line, nothing is saved and the fake
  shows no other dialog; `agents_add_custom` with the same answers never calls `ask_add`; a
  custom agent kept with such a program resolves to `Refused`.
- `chosen_programs_are_kept_in_plain_form` (Windows runner): a pick answered with a `\\?\C:\…`
  path is kept and listed as `C:\…`.
- `custom_programs_come_from_the_dialog`: the program is the fake's `pick_program` answer; no
  argument of the command carries a path.
- `cancelled_dialogs_change_nothing`: a cancel at the file dialog or at `ask_add` answers `null`
  and leaves `agents.json` unchanged.
- `agents_dto_shapes`: `AgentInfo` and `AgentList` serialise in camel case.

## Steps

- [ ] Tests from the test author (blind), red.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commit `feat(P6-T07): …`; review; set this task `done`.
