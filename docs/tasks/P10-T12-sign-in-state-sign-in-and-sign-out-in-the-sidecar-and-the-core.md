---
id: P10-T12
title: "Sign-in state, sign-in and sign-out in the sidecar and the core"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T02]
test_commit: 22f7df6446865a279c91e8e007b0c1844fa5f7b8
feat_commit: 98792448b66005b33064676399ad360305ec1df1
---

# P10-T12: Sign-in state, sign-in and sign-out in the sidecar and the core

Lane F. Spec: Goal 8, Research R8, Section 8, Decisions 16 to 20; Plan 6b's P6-T19 (its sign-in
part) and P6-T21 (its sign-out part) rebased on 1.0.0 without Plan 6b's terminal machinery; P10-S1
E5's rulings and `fixtures/release-1-1/account.json`.

## Files

- Modify: `sidecar/src/acp/{connection,decode-common,account,list,limits,types}.ts`,
  `app/src-tauri/src/agents/signin.rs`
- Tests: new `sidecar/tests/{acp-account,acp-terminal-auth}.test.ts`,
  `app/src-tauri/tests/agents_signin.rs`; delete `app/src-tauri/tests/stubs_10_f.rs` and
  `sidecar/tests/stubs-10.test.ts`
- Changelog: `changelog.d/agent-sign-in-core.added.md`

## Behaviour

### Sidecar

- Every `initialize` declares `clientCapabilities.auth.terminal: true` (`connection.ts`, beside
  `fs` and `terminal`).
- `decodeAuthMethods` keeps a terminal method's `args` (strings, at most `MAX_AUTH_ARGS` of
  `MAX_AUTH_ARG_CHARS`; a method past either is dropped whole) and `env` (an object of strings, at
  most `MAX_AUTH_ENV` names; past it the method is dropped), recognising `type: "terminal"` as
  today's `_meta` forms are. `decodeCapabilities` reads `agentCapabilities.auth.status` and
  `.logout` into `AgentDescription.authStatus` and `.logout`.
- `account.ts`, each on a short-lived process as `agent/describe` starts one (the shared counter,
  always stopped, also after a failure or a time-out): `agent/authStatus` sends `initialize`, then
  `auth/status` (`AUTH_STATUS_TIMEOUT_MS`) only when declared, and answers `{ state, account }`
  with `state` mapped (`not_required` → `notRequired`; an unknown word → `unknown`; undeclared →
  `notDeclared`) and `account` the first account's label (cut at 200 characters, hidden characters
  marked); `agent/signIn` sends `initialize`, then `authenticate` with the method id (the existing
  300 s), refusing an id `initialize` did not list or one of a terminal method; `agent/logout`
  sends `initialize`, then `logout` (`LOGOUT_TIMEOUT_MS`) only when declared, and answers
  `{ supported }`.

### Core

- `agents_auth_status(id)`, `agents_sign_in(id, methodId)` and `agents_sign_out(id)` resolve the
  agent's consented launch with Plan 6's resolver and call the three requests through
  `AgentHost::agent_request` (made `pub(crate)` with extra parameters by P10-T02, A31) in the home
  folder.
- **A terminal sign-in from a session** (`agent_sign_in_terminal(key, methodId)`): the method comes
  from the session's latest `authRequired` event in `AgentHost::history(key)`, never from the page
  (a method not there, or not a terminal method: "This sign-in method does not run in a
  terminal"); the launch is resolved again from the session's agent id; the command is the
  launch's program and arguments, then the method's `args`; the environment is the agent's
  (`host.agent_env()`) with the method's `env` over it. Refused, naming it: a variable of the
  spec's list (Section 8) or starting with `DYLD_` or `LD_`, in any case; hidden, tag or control
  characters anywhere. On Windows a `.cmd` or `.bat` program runs through `<system
  root>\System32\cmd.exe /d /s /c` under Plan 6's character rule (the sidecar's
  `acp/windows.ts` rule, ported), and any other extension but `.exe` is refused. The question,
  through `EditConsent::confirm_run`: "Sign in to `<agent command>` in a terminal tab:", the
  command line word for word, the variables it sets, "It runs as you.", "Run" and "Cancel", within
  `confirm_fits` (else "This sign-in command is too long to show"). On "Run" the terminal opens
  through `PtyHub::open_command` with `Runs::Agent` (spec, A58), titled "Sign in: `<agent
  command>`", in the session's folder,
  and the command answers `TerminalOpened { ptyId, title }`; "Cancel" answers `null` and starts
  nothing.
- `agents_sign_in_terminal(id, methodId)` does the same for a method of a description the core made
  itself (`agent/describe` through `AgentHost`, kept per agent id and launch for the app run; made
  again when missing), in the home folder; the page sends `id` and `methodId` only (spec,
  Amendments from the design review, A27).
- **Variables** refused also (A28): `NODE_PATH`, `BASH_ENV`, `ENV`, `ZDOTDIR`, `PYTHONPATH`,
  `PYTHONSTARTUP`, `PYTHONHOME`, `RUBYOPT`, `PERL5OPT`, `JAVA_TOOL_OPTIONS`, `_JAVA_OPTIONS`,
  `ELECTRON_RUN_AS_NODE`, `COMSPEC`, `SystemRoot`, in any case.
- **Sign out** (`agents_sign_out`) asks natively first through `EditConsent::confirm_run` ("Sign out
  of `<command>`? Its open sessions may stop working until you sign in again.", "Cancel" first);
  Cancel answers `{ supported: true, done: false }` and starts nothing (A29).
- `agents_auth_status(id)` answers `{ state: "notChecked" }` for an agent not described this app
  run, unless the call says `check: true` (Settings' "Check") (A29).

## Interfaces

Copied from P10-T02:

```ts
// sidecar/src/protocol.ts
type AuthMethod = { id: string; name: string; description: string | null; terminal: boolean;
  args: string[]; env: Record<string, string> };
type AgentDescription = { /* as today, with */ authStatus: boolean; logout: boolean };
// requests: "agent/authStatus" | "agent/signIn" | "agent/logout",
//   params { agent: AgentLaunch; cwd: string; methodId?: string }
type AuthStatus = { state: "authenticated" | "unauthenticated" | "notRequired" | "unknown"
  | "notDeclared" | "notChecked"; account: string | null };
// sidecar/src/acp/limits.ts
export const MAX_AUTH_ARGS = 32, MAX_AUTH_ARG_CHARS = 4_096, MAX_AUTH_ENV = 64;
```

```rust
// app/src-tauri/src/agents/signin.rs
#[derive(Serialize)] #[serde(rename_all = "camelCase")]
pub struct TerminalOpened { pub pty_id: String, pub title: String }
pub fn sign_in_terminal_with(host: &AgentHost, ptys: &PtyHub, consent: &dyn EditConsent,
    resolve: &dyn Fn(&str) -> Option<Launch>, key: &str, method_id: &str)
    -> Result<Option<TerminalOpened>, String>;
pub fn sign_in_terminal_for_agent_with(host: &AgentHost, ptys: &PtyHub,
    consent: &dyn EditConsent, launch: &Launch, method: &AuthMethodRecord, home: &Path)
    -> Result<Option<TerminalOpened>, String>;
pub fn terminal_command(launch: &Launch, method: &AuthMethodRecord, os: Os)
    -> Result<PtySpecParts, String>;                // program, args, env; the refusals
```

Sidecar tests use the existing fake ACP agent (`sidecar/tests`' fake program) with its answers
scripted per test; core tests use a host built over the fake sidecar and a `FakeConsent`; no real
agent and no terminal window.

## Tests

Sidecar, `sidecar/tests/acp-account.test.ts`: `initialize_declares_terminal_auth`,
`auth_status_answers_where_declared`, `undeclared_status_answers_not_declared`,
`unknown_states_read_as_unknown`, `sign_in_authenticates_and_stops`, `logout_where_declared`,
`logout_undeclared_is_unsupported`, `short_lived_processes_always_stop` (also after a time-out,
with an injected clock).

Sidecar, `sidecar/tests/acp-terminal-auth.test.ts`: `terminal_methods_keep_args_and_env`,
`terminal_method_args_are_capped` (32 and 33 arguments; 4,096 and 4,097 characters; 64 and 65
variables).

Rust, `app/src-tauri/tests/agents_signin.rs`: `terminal_sign_in_uses_the_recorded_method`,
`a_method_not_in_the_event_is_refused`, `the_launch_is_resolved_again`,
`method_args_follow_the_launch`, `trust_variables_refuse_the_method` (each listed name, lower case
too, and `DYLD_` and `LD_` names), `hidden_characters_refuse_the_method`,
`the_question_shows_the_command_word_for_word`, `cancel_starts_nothing`,
`run_opens_a_titled_terminal_in_the_session_folder`, `settings_sign_in_runs_in_the_home_folder`,
`settings_terminal_sign_in_uses_the_core_s_description`
(the page's arguments are never read), `args_and_env_never_reach_the_page` (an `authRequired`
event and a description as the page gets them), `sign_out_asks_natively`,
`status_is_not_asked_for_undescribed_agents`, `more_variables_refuse_the_method`;
`#[cfg(windows)]` on the hosted runner `cmd_shims_follow_the_character_rule` (a `.cmd` program
runs through `cmd.exe /d /s /c`; an argument with `&` is refused).

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T12)`.
- [ ] Implementer until green; `cargo xtask check`; the hosted Windows runner's result;
  `feat(P10-T12)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.

## From P10-S1

P10-S1's rulings (spec, Amendments from P10-S1) hold over the passages above.

- **Account (P7).** All account requests are stable in the protocol's schema (2.15.0). `account`
  is the label of the first account marked `active`, else of the first. Fixture:
  `fixtures/release-1-1/account.json`.
