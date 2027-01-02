# Release 1.3.1 Implementation Plan (Plan 14)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to
> implement this plan task by task, with the blind-test protocol. Each task's status and its full
> detail live in `docs/tasks/<id>-<slug>.md`; this plan carries the rules shared by all of them.

**Goal:** first (the owner's R6), sessions of the default agent, `codex-acp`, `copilot` and
`gemini` side by side, each signed in to its own subscription: a folder of its own for the two
rows that passed the probe (`codex-acp` with its companion `codex`, and `kimi`) on Linux and
macOS, the agent's own sign-in for the other five rows, and a chooser of where to sign in (R7);
then the eleven Minors 1.3.0 left and every open pull request of the dependency bot, released as
**1.3.1** under the owner's release rule.

**Architecture:** `AgentRow.account` carries each row's `AccountSpec`; a new
`agents/agent_account.rs` computes one `connection_env` for every call, writes the fixed config,
reads the status by the spec's answers, opens the sign-in tab and signs out or removes the folder;
`account.rs`'s commands hand an `AgentAccount` connection to it, each sign-in tab keyed
`agent:<profile id>`; a new `agent/connection_start.rs` checks a chat start's connection and
refuses the agent's own sign-in on it; `start_request_in` passes the environment to the host, the
host to the sidecar (its launch parsed within limits), the sidecar over `agentEnv`. Every program
a connection runs (the companion included) asks before it first runs. The lazy connection
form chooses the agent first; the new-session dialog offers the agent's connections. A new
`agents/own_sign_in.rs` lists every row with its kind and opens an own row's documented sign-in
command in a terminal tab; the lazy `SignInChooser` is where every "Sign in…" leads (spec O1 to
O9, and the design review's DR1 to DR30).

**Tech stack:** as 1.3.0; no new crate, no new npm package.

**Base:** `lane/p14-design` (this design, from `lane/p14-s1` at `aee86e58`, on 1.3.0's line:
`e41ed119` is `release/1.3.0`'s tip `e8de4e0c` plus the 1.3.0 record). After the design review,
`lane/p14-int` is made from it. P14-T02 starts from `lane/p14-int` and merges first; lanes A to F
branch after that merge. Every test branch starts where its lane does; P14-T07 after all merges.
Local `main` stays.

**Spec:** `docs/specs/2027-01-02-release-1-3-1.md` (Decisions and later Amendments binding).

**The release rule (the owner's, binding).** P14-T07 tags v1.3.1 on a remote branch
`release/1.3.1` and runs the release workflow there, which publishes a pre-release. The remote
`main`, the tap, the bucket and the README's download links stay on 1.2.0 until the owner checks
and merges; P14-T07 does not push `main` or update them, and never touches `release/1.3.0` or
another `release/*` branch or tag.

## Global Constraints

Plan 1's and Plan 2's Global Constraints apply unchanged, plus the owner rules:

- Identity MrArnon <max.polyakov.vrn@gmail.com> only; no employer or organisation names anywhere.
- No brand or product names in UI text, docs prose or changelog fragments; agent programs only as
  commands in code spans (`codex`, `kimi`) and in tables.
- Never take focus from the owner's browser: headless browser checks only, never a built app
  binary, no `open -a`, no `qlmanage -p`, no `cargo tauri dev`.
- Never install anything globally; never push, stash or amend from an agent; `--no-verify` only
  for test authors in sparse trees.
- **No other agent's program runs in a lane** (the probe is done): every test uses fake programs
  that print the probe's synthetic answers, in temporary folders with a temporary home; no real
  sign-in, no device code asked for, no model request.
- Tests never touch the owner's real config, home, keychain or accounts; fixtures synthetic, fake
  values obviously fake (`sk-FAKE-…`).
- Windows-only tests run on the hosted Windows runner, with margins in seconds.
- Rust lanes never edit crate roots and run `cargo clippy --workspace --all-targets -- -D warnings`.
- Load rule: implementers run `cargo xtask check --fast`, `cd app/ui && npx vitest run && npx tsc
  --noEmit`, targeted cargo tests and, for Rust, `cargo xtask windows-check`; never the full
  `cargo xtask check` (the controller runs it after merges).
- Edits in hunks of at most 80 lines; comments minimal and free of task ids.

## Review Focus

- **Side by side (R6, the first priority)**: the default agent, `codex-acp`, `copilot` and
  `gemini` sessions live at once, each with its own environment and nothing leaking between them
  (spec O6's two layers); an own row's tab and sessions carry no connection's variable and no
  profile's folder; Peroun never reads, moves or signs out an own row's credentials.
- **The chooser (R7)**: every "Sign in…" of Connections and the start card opens it, focused on
  where it was pressed; keyboard (arrows, Home, End, Escape, focus back) and screen reader (named
  dialog, described entries, status line); the texts word for word (O4); not installed and not
  available rows as text; lazy, 0 B on the first chunk.
- **One environment per call** (A4): status, sign-in tab, sign-out, chat run and delete each get
  `connection_env`; every `clear_env` name absent or empty, prefixed names included; the folder
  variable set; the recorded environment asserted in tests, the sidecar's included.
- **Consent and tab keys** (DR2, DR3): no program runs for a connection before its consent, none
  when Connections or the chooser opens unconsented; each agent connection's tab is its own
  (`agent:<profile id>`), takes no code, and ends before its sign-out or delete (DR7).
- **The default agent's paths are untouched** by the kind: `settings_for_start`,
  `config_dir_for`, `account_roots`, the default connection and the default agent's terminals
  never take an agent connection's folder; the default agent's `auth logout` never runs for it.
- **The fixed config**: only in the connection's own folder, never through a link, 0600, only the
  one key changed, written before every call.
- **Removal for good is link-safe** (A6): a link in the folder's place or inside it is removed as
  the link; nothing outside the folder is followed or removed.
- **No sign-in over a signed-in connection** (A5); the chat's sign-in card never signs the owner's
  setup in for a session on a connection (A7).
- **Windows refuses** the folder kind everywhere, with A3's line (a chat start included, DR26),
  and offers `codex-acp` and `kimi` as their own sign-in (DR1).
- **The sidecar's launch parse** keeps `env`, `unset`, `unsetPrefixes` and `connection` within the
  Limits and refuses anything else (DR5); a deleted connection never resumes on "Use my settings".
- **The fixed config's read-back** refuses a quoted, dotted, tabled or profiled key, an indented
  header and an escaped key (DR10, DR29).
- **A delete never strands a folder** (DR7, DR30): the record goes first, a session started
  meanwhile puts it back.
- **A tab choice that fails stays in the chooser** with its line and focus (DR28).
- **The Minors' fixes** each close what the record named, with a test that fails on 1.3.0.
- **Accessibility**: the "Agent" select has a name; the guide's agent steps read in order; the
  "needs `codex`" line is text in the select's description, not only a disabled option; one
  dialog at a time, focus where DR16 and DR17 say; the new CSS on tokens only (DR25).
- **Budgets** as the spec's table (the first chunk within the 173,610 B cap); **blind tests
  unchanged**: `git diff <test_commit> HEAD -- <test paths>` is empty per lane.

## Lanes and file ownership

Lanes are file-disjoint after P14-T02. A lane edits only its files; a needed change elsewhere is a
concern to the controller.

| Lane | Task | Files (implementation) | Tests |
| --- | --- | --- | --- |
| — | P14-S1 | none (done: spike S17, `docs/spikes/s17-*`) | — |
| — | P14-T02 | the frozen hunks below (types, stubs, the run plumbing, the two specs' data) | `app/src-tauri/tests/interfaces_14.rs`, `sidecar/tests/{acp-connection-env,agents-side-by-side}.test.ts`, `app/ui/tests/interfaces-14/**`, `crates/peroun-agents/tests/account_specs.rs`; the named `AgentRow` literal in `crates/peroun-agents/tests/smoke.rs` |
| A | P14-T03 | `app/src-tauri/src/agents/agent_account.rs` (the stubs' bodies), `agents/account.rs`, `profiles.rs` | `app/src-tauri/tests/{agent_account_env,agent_account_status,agent_account_sign_in,agent_account_delete}.rs` |
| A2 | P14-T10 | `app/src-tauri/src/agent/connection_start.rs` (the stubs' bodies) | `app/src-tauri/tests/{agent_account_runs,agents_side_by_side}.rs` |
| B | P14-T04 | `app/ui/src/profiles/{ProfileForm.tsx,ProfilesPanel.tsx}`, `workspace/NewSessionDialog.tsx`, `demo/release131.ts` (new) | `app/ui/tests/p14-connections/**`, `app/ui/tests/demo/release131-scenes.test.tsx` |
| E | P14-T08 | `app/ui/src/profiles/{AccountSignIn.tsx,SignInGuide.tsx,signInGuide.css,account.css}`, `profiles/SignInChooser.tsx` and `profiles/signInChooser.css` (new), `demo/release131Chooser.ts` (new) | `app/ui/tests/p14-sign-in/**`, `app/ui/tests/demo/release131-chooser.test.tsx` |
| F | P14-T09 | `app/src-tauri/src/agents/own_sign_in.rs` (the stubs' bodies), `crates/peroun-agents/src/own.rs` (the five rows' table) | `app/src-tauri/tests/{agent_own_sign_in,agent_rows_listing}.rs`, `crates/peroun-agents/tests/own_specs.rs` |
| C | P14-T05 | `app/src-tauri/src/power.rs`, `app/src-tauri/src/pty.rs`, `crates/peroun-tables/src/**` | `app/src-tauri/tests/{power_count,power_linux_cat,pty_echo_open_line}.rs`, `crates/peroun-tables/tests/parquet_dictionary_size.rs`; the Windows repaint and zeroing tests in `app/src-tauri/tests/pty_secret.rs` (new tests only) |
| D | P14-T06 | `app/ui/src/workspace/{EmptyState.tsx,NodePanel.tsx,RowMarks.tsx,interruptedMarks.tsx}`, `workspace/settings13/KeepAwakeRows.tsx`, `agents/InterruptedLine.tsx` | `app/ui/tests/p14-leftovers/**` |
| — | P14-T07 | after the merges: version files, `CHANGELOG.md`, `changelog.d/**`, `README.md` (feature lines), `docs/verification/plan-14.md`, `docs/tasks/P2-T16-*.md`, the 1.3.0 spec's Q1 amendment line (L7), `CONTEXT.md`, task front matter, the bot pull requests still open | `app/ui/tests/p14-release/**` |

**Frozen by P14-T02** (no lane edits these hunks afterwards; P14-T02's task file lists each):
`crates/peroun-agents/src/table.rs` (the types and `AgentRow.account`), `rows.rs` (`account:
None` on every row, then lane A's), `app/src-tauri/src/profiles.rs` (the `AgentAccount`
variant and its arms, then lane A's), `agents/mod.rs` (`pub mod agent_account;`),
`agents/agent_account.rs` (the signatures and `ConnectionEnv`), `agents/account.rs` (the
dispatch hunks at the top of the six commands, then lane A's), `agent/host.rs` (`start_agent`'s
`env` argument, `agent_params`, `session_profile`), `agent/commands.rs` (`start_request`'s
call), `lib.rs` (`agents_account_rows` registered; `PowerState::chat_source` wired),
`power.rs` (`chat_source`'s stub, then lane C's), `sidecar/src/acp/{connection.ts,limits.ts}`
and the agent launch type, `app/ui/src/{api.ts,agent-types.ts}` (the kind, `AgentAccountRow`),
`profiles/accountApi.ts` (`agentsAccountRows`), `workspace/Workspace.tsx` and
`agents/ListedSessionSlot.tsx` (the resume promise), `InterruptedLine.tsx`'s prop types (then
lane D's), `demo/{main.tsx,scenes.ts}` (the `p14-*` scene names), `app/ui/lazy-chunks.d/**`.
For R6 and R7 (spec O7) also: `crates/peroun-agents/src/lib.rs` (`pub mod own;`) and `own.rs`
(the types, `FOLDER_WHY`, `connection_on`; the table then lane F's), `agent_account.rs`'s
`companion` (real), `agents/mod.rs` (`pub mod own_sign_in;`), `agents/own_sign_in.rs` (the
signatures and `AgentAccountRow`, then lane F's), `lib.rs` (`agents_own_sign_in` registered),
`accountApi.ts` (`agentsOwnSignIn`), `agent-types.ts` (`ChooserFocus`), the props types in
`AccountSignIn.tsx` and `SignInGuide.tsx` (then lane E's), `demo/release131Chooser.ts` (a stub
module lane E fills). From the design review (spec DR4 to DR13): `rows.rs` (the two specs and
`codex-acp`'s hint, real), `agent/acp.rs` (`start_refusal`'s spec rule, `start_with_agent`'s call,
`agent_authenticate`'s refusal call), `agents/signin.rs` (`agent_sign_in_terminal`'s refusal
call), `agent/commands.rs` (`consented_launch_on`, `start_request_in`, real), `agent/host.rs`
(`start_agent_in`, the launch's `connection`), `agent/mod.rs` (`pub mod connection_start;`),
`agent/connection_start.rs` (the signatures, then lane A2's), `agents/account.rs`
(`account_auth_status`'s `check`), `agent_account.rs` (`AgentAccountDeps.consented`, the `live`
arguments), `own_sign_in.rs` (`own_sign_in_with`'s signature), `sidecar/src/server.ts`
(`parseLaunch`), the sidecar's ACP `authRequired` (`account` from the launch's `connection`),
`demo/fake.ts` and the `DemoScene` type (the new calls' handlers, `accountRows`, `ownStatus`).

**Changelog fragments**, each lane its own: `agent-connections-core.added.md` (A),
`agent-connections-form.added.md` (B), `known-limits-core.fixed.md` (C), `known-limits-ui.fixed.md`
(D), `sign-in-chooser.added.md` (E), `agents-own-sign-in.added.md` (F),
`agent-connections-runs.added.md` (A2); P14-T07 writes `quit-keys.changed.md` (L7) and any bot
update's.

**Merges** into `lane/p14-int` in the order T02, C, D, A, A2, F, B, E; each followed by the
controller's full gate. Lane A2 branches after lane A's merge (it calls A's `connection_env` and
`write_fixed_config`); its blind tests may be written earlier. Lanes A, A2, C and F run on the
hosted runners (`ci/p14-a`, `ci/p14-a2`, `ci/p14-c`, `ci/p14-f`, Windows among them) before their
merge; the controller pushes.

## Estimate

Design review 30 min, its fixes 30 min, the re-review and the design check 30 min; P14-T02 120
min; blind tests 45 min (in parallel); lanes 90 min (A up to 120, then A2 45; E and F in parallel
with the others); merges and gates 90 min; P14-T07 (the bot's pull requests, final review, one fix
wave, dry run, pre-release) 180 min. Total on the critical path (design rounds 90, P14-T02 120,
blind tests 45, lanes A then A2 165, merges 90, P14-T07 180): 690 min, about 11.5 h.

### P14-S1: The probe

- [x] The seven rows on Linux, four on macOS; two rounds (S17). Done at `aee86e58`.

### P14-T02: Interfaces

- [ ] Types, stubs and the frozen hunks; interface tests green.

### P14-T03 to P14-T06, P14-T08 to P14-T10: Lanes A to F and A2

- [ ] Blind tests per task file; implementation inside the lane's files.

### P14-T07: Verification and 1.3.1

- [ ] Gates, the bot's pull requests, final review (UI, core, spec, security), one fix wave, the
  pre-release; the owner asked to check.

## Deferred

The spec's [Not in this plan](../specs/2027-01-02-release-1-3-1.md#not-in-this-plan).
