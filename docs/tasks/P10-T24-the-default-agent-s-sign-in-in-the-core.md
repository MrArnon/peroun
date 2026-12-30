---
id: P10-T24
title: "The default agent's sign-in in the core"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T02]
test_commit: 905669b58f615ee39afb178391f99626d358ddc7
feat_commit: 66d625323b6e843b743dcfb0f3f2eed8a7c50f08
---

# P10-T24: The default agent's sign-in in the core

Lane N, first. Spec: Goal 22; Amendments from the design review, "The default agent's sign-in
(item 20)", A59 to A71; P10-S1 E12's ruling. The owner asked to sign in with a subscription or an
organization's account without a terminal, in a connection their gateway settings cannot reach.

## Files

- Modify: `app/src-tauri/src/agents/account.rs`, `app/src-tauri/src/profiles.rs`,
  `sidecar/src/claude/accountSignal.ts`
- Tests: new `app/src-tauri/tests/{account_sign_in,account_connections}.rs`, new
  `sidecar/tests/account-signal.test.ts`, the fake program `app/src-tauri/tests/helpers/
  fake_agent_login.rs` over `fixtures/release-1-1/account/`; deletes
  `app/src-tauri/tests/stubs_10_n.rs`
- Changelog: `changelog.d/account-sign-in-core.added.md`

## Behaviour

- **The program and its environment.** Every run (status, login, logout, the fallback tab) uses
  the agent program `peroun_paths::find_claude` finds, through the runner's argument lists, with
  the nested-session variables removed. For `"inherit"` it gets the owner's own environment; for
  an account connection, `CLAUDE_CONFIG_DIR` set to its folder and the isolation policy's blanked
  names removed (A63).
- **Status** (`account_auth_status`): the status command E12 ruled, 30 s, read by its ruled
  fields into `AccountStatus`; no status command, a time-out or an unreadable answer is
  `unknown`. For `"inherit"`, `routed` is the host when the owner's agent user settings `env` or
  Peroun's environment hold `ANTHROPIC_BASE_URL`, and `"another provider"` when they hold an auth
  token or key variable, a provider switch or `apiKeyHelper` (A64); sign-in is then refused with
  that line.
- **Choices** (`account_sign_in_choices`): E12's ruled list for the program's version, empty for
  a version outside it.
- **Sign in** (`account_sign_in`): refuses a choice id not in the list and a connection signed in
  already; one run per connection (a second answers the running `loginId`). Spawns the login in
  a hidden pty (`peroun_pty::Pty`, 120×40, never in `PtyHub`), with E12's option for the choice
  or, when E12 ruled keys, those keys only after the exact menu text is seen. Reads the output
  ANSI-stripped into a buffer capped at `ACCOUNT_OUTPUT_MAX`; emits `url` once on the first line
  matching E12's address pattern (https, at most 2,048 characters, no control or format
  character) and opens it through the injected opener unless E12's rule says the program did;
  `done` when the program exits 0 and a status run then answers `signedIn`; `failed` with the
  last line (at most 300 characters) otherwise. A61's cases stop the process group and open the
  fallback tab (`account_sign_in_terminal`'s path), then emit `fallback` with its `ptyId`.
  `ACCOUNT_SIGN_IN_MS` ends it as `failed` ("Signing in took too long"). The buffer is dropped at
  the end; nothing is logged but the phase.
- **Cancel** (`account_sign_in_cancel`): stops the run's process group; the event is `failed`
  with "Cancelled".
- **The fallback tab** (`account_sign_in_terminal`): `PtyHub::open_command` with `Runs::Agent`,
  the login command and option of the choice (none when `choiceId` is null), the same
  environment, titled "Sign in: `<agent command>`", in the home folder.
- **Sign out** (`account_sign_out`): `EditConsent::confirm_run` with A62's text (Cancel answers
  `{ supported: true, done: false }`), then the ruled logout, 30 s; no logout command answers
  `{ supported: false, done: false }`.
- **Account connections** (`profiles.rs`): `ProfileKind::Account` saved (no secret), its folder
  `<app data>/accounts/<id>/` made at first use with mode 0700 (a link or another owner's folder
  refused), empty (A65); `config_dir_for` answers it; `settings_for_start` gives the isolation
  policy's settings and nothing else; delete asks, signs out, then moves the folder to the Trash
  (`peroun-edit`'s `trash`), keeping it when the sign-out fails. On macOS, when E12 ruled the
  keychain entry shared, `save` refuses the kind with "Not available on this system yet" (A68).
  `account_roots` answers each account folder's `projects` (A66), so the index reads them.
- **The default** (`profiles_default_get`, `profiles_default_set`): `defaultId` in
  `profiles.json`, written with the rest under the store's lock; absent, or naming a connection
  that is gone, answers `"inherit"`; a successful sign-in while none is stored sets it to that
  connection (A70).
- **The signal** (`accountSignal.ts`): answers the connection for exactly the SDK error E12
  recorded for a signed-out program, `null` for anything else.

## Interfaces

```rust
// app/src-tauri/src/agents/account.rs
pub const ACCOUNT_RECOGNISE_MS: u64 = 20_000;
pub const ACCOUNT_SIGN_IN_MS: u64 = 600_000;
pub const ACCOUNT_OUTPUT_MAX: usize = 65_536;
pub struct AccountDeps<'a> { pub program: &'a Path, pub env: &'a [(String, String)],
    pub open_url: &'a dyn Fn(&str), pub consent: &'a dyn EditConsent, pub version: &'a str }
pub fn status_with(deps: &AccountDeps<'_>) -> AccountStatus;
pub fn routed_with(user_settings_env: &Map<String, Value>, env: &[(String, String)])
    -> Option<String>;
pub fn sign_in_with(deps: &AccountDeps<'_>, choice: &str, emit: &dyn Fn(AccountSignInEvent))
    -> Result<String, String>;
// app/src-tauri/src/profiles.rs
pub enum AccountSignIn { Subscription, Organization }
pub fn config_dir_for(&self, id: &str) -> Option<PathBuf>;
pub fn account_roots(&self) -> Vec<(String, PathBuf)>;      // (connection id, its projects folder)
```

```ts
// sidecar/src/claude/accountSignal.ts
export function accountSignal(event: unknown, connection: string): string | null;
```

## Tests

Rust, `app/src-tauri/tests/account_sign_in.rs`, each with the fake program under a temporary
home and a recording opener: `status_reads_the_ruled_fields` (signed out, each kind, an unreadable
answer, a time-out), `use_my_settings_routed_elsewhere_refuses_sign_in` (a base address, a key
variable, a provider switch, `apiKeyHelper`), `choices_follow_the_ruled_versions`,
`sign_in_opens_the_address_once_and_waits` (the opener called once; `done` after exit 0 and a
signed-in status), `an_unknown_prompt_falls_back_to_a_tab`, `a_paste_code_prompt_falls_back`,
`silence_falls_back_after_20_s` (an injected clock), `cancel_stops_the_process_group`,
`output_is_capped_and_never_logged` (65,536 and 65,537 bytes; the log holds the phases only),
`a_bad_address_falls_back` (http, 2,049 characters, a control character), `sign_out_asks_first`.

Rust, `app/src-tauri/tests/account_connections.rs`: `an_account_folder_is_private_and_empty`
(mode 0700 on Unix, a link refused), `account_runs_get_their_folder_and_blanks`
(`CLAUDE_CONFIG_DIR`, no owner's variable or setting), `deleting_signs_out_then_trashes` (a
failed sign-out keeps the folder; the Trash faked),
`account_sessions_are_indexed_with_their_connection`,
`macos_refuses_the_kind_when_the_keychain_is_shared`, `the_default_is_stored_and_survives`
(absent, set, its connection deleted), `the_first_sign_in_becomes_the_default` (and a second does
not change it). Both files run on the hosted macOS, Windows and Linux runners (A71).

Sidecar, `sidecar/tests/account-signal.test.ts`: `the_ruled_error_names_the_connection`,
`other_errors_name_nothing`.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T24)`.
- [ ] Implementer until green; `cargo xtask check`; the hosted runners' results; `feat(P10-T24)`.
- [ ] Reviewer: spec compliance, the test diff empty, nothing of a sign-in logged or stored, the
  gate.

## From P10-S1

P10-S1's rulings (spec, Amendments from P10-S1) hold over the passages above.

- **The program's commands (P13).** `claude auth login` with `--claudeai` (default), `--console`
  or `--sso`, no menu, no pty; it prints "If the browser didn't open, visit:" then the address and
  runs `BROWSER` with it; `claude auth status` JSON, exit 1 signed out; `claude auth logout` exit 0.
  Credentials at `<folder>/.credentials.json` (Linux, Windows) and a keychain entry named per folder
  on macOS (A68 holds); transcripts under `<folder>/projects`. Recognised version: 2.1.358. Fixtures:
  `fixtures/release-1-1/account/`. Add a hosted macOS check that the fake program is started with
  `CLAUDE_CONFIG_DIR` set to the connection's folder.
- **Not signed in (P13).** `ready` with `apiKeySource: "none"`, then an assistant message with
  `error: "authentication_failed"`, then an error result, before any model request. The agent keeps
  the first message in that session's transcript unanswered; for A69 the sidecar keeps the text and,
  on `done`, sends it in a new session.
