---
id: P14-T07
title: "Verification and 1.3.1"
plan: plan-14-release-1-3-1
status: todo
depends_on: [P14-T03, P14-T04, P14-T05, P14-T06, P14-T08, P14-T09, P14-T10]
test_commit: null
feat_commit: null
---

# P14-T07: Verification and 1.3.1

Runs on `lane/p14-int` after lanes A to F and A2 have merged. It verifies everything since 1.3.0 in
**one** round and releases it as **1.3.1**. The browser demo with the test browser driver,
headless, is used for the visual checks. Tag and push without asking, within the release rule.

**The release rule (the owner's, binding).** v1.3.1 is tagged on a remote branch `release/1.3.1`
and the release workflow runs there; it publishes a pre-release. The remote `main`, the tap, the
bucket and the README's download links stay on 1.2.0 until the owner checks and merges; this task
does not push `main` or update them, and never touches `release/1.3.0` or another `release/*`
branch or tag. `release/1.3.1` is pushed once, never forced, never deleted. The owner is asked to
look once it is all on `release/1.3.1`.

## Files

- Create: `docs/verification/plan-14.md`, `app/ui/tests/p14-release/**`
- Modify: `app/ui/src/demo/**` and `app/ui/tests/demo/**` (fixes only), `README.md` (the feature
  line for agent connections; not the download links or install versions),
  `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`, `CONTEXT.md` (agent connection,
  companion program), `docs/specs/2027-01-01-release-1-3-0.md` (one amendment line under Q1 for
  L7), `CHANGELOG.md`, `changelog.d/**` (fragments removed; `quit-keys.changed.md` added first),
  `docs/tasks/*.md` front matter (P11-T10 done with Plan 14)
- Version 1.3.1 in the files 1.3.0 changed (the Rust manifests, `tauri.conf.json` and the page
  policy control's copy, the UI's and the sidecar's `package.json`, both lock files)
- Review shots stay in `/tmp/peroun-1-3-1-shots/`; no new image enters `docs/images/` unless the
  README's feature line needs one (then under 300 KB).

## The bot's pull requests (item 13, B1)

Before the final review: list every open pull request of the dependency bot (REST API, `curl`,
unauthenticated); #13 to #15 are in 1.3.0 already and only recorded. Merge each new one into
`lane/p14-int` with its commits (no squash), adapt where a gate fails, and record each by number,
title and result. An update that cannot be adapted in the release's time is held back only by a
controller ruling that names it and the release it moves to. Each closes when the owner's merge
puts its commits on `main`; the record lists them under "The owner's steps after the check". A
pull request opened after the tag waits for the next release.

## Browser checks

On the demo build, headless, with the served page policy as a response header: the `p14-*`
scenes, `settings` (Connections unfolded, the form with "Agent" open on each choice), `chat`, the
new-session dialog with an agent chosen, the chooser opened from each place (spec O4) and
walked by keyboard alone, and the 1.3.0 scenes, in light and dark, at 1280×800,
900×700 and 1280×1200: no page scroll or overflow; the form, the agent guide and the
connections list in the app's look; the "needs `codex`" line readable; a fresh `chat` load fetches
no `ProfileForm`, `SignInGuide` or `NewSessionDialog`; no request outside the app's origin,
including while the guide's Copy is pressed. Findings fixed in one wave and shot again.

## Cross-lane tests

`app/ui/tests/p14-release/`:

- `an_agent_connection_from_form_to_session`: the form saves an agent connection (lane B), the
  connections list names the agent, and the new-session dialog lists it for that agent only.
- `the_default_agent_never_sees_an_agent_connection`: the default select, the new-session dialog
  for the default agent and the start card list none.
- `a_refused_resume_on_a_connection_keeps_the_line`: an interrupted record of a session on an
  agent connection (lane D's line) whose start is refused keeps the line with the error.
- `four_agents_side_by_side` (R6, the release's first priority): from the new-session dialog,
  the default agent on a subscription connection, `codex-acp` on a folder connection, `copilot`
  and `gemini` on "Use my settings" start one after another while the others run; four sessions
  show live at once, each with its agent and profile in its start request.
- `every_sign_in_leads_to_the_chooser` (R7): the "Use my settings" row, a connection's row, an
  own row, the form, "Sign in somewhere else…", the start card and a connection session's sign-in
  card each open it, focused where pressed (spec DR15 to DR17, DR6).

The core tests of lanes A, C and F run on the hosted runners of all three systems. The record
names the version of each agent program whose documentation spec O1 read (2027-01-02), the
documentation line behind each own sign-in command and what S17 observed for it (spec DR-F
Minor 5), so a later release checks them again.

## Manual checks added to P2-T16

A "Release 1.3.1" list on macOS and Linux: add a `codex-acp` connection (with `codex`
installed) and a `kimi` one with a test account the owner chooses; sign in through the guide;
the status reads signed in; a chat session on each runs in its folder (the owner's own agent
setup untouched); sign out; delete (the folder gone, not in the Trash); no new keychain item for
either agent, the sign-in file in the connection's folder instead; on
Windows: the "Agent" select offers only own sign-ins (`codex-acp` and `kimi` among them, spec
DR1), a stored folder connection shows the line and deletes with no run; the start area after "Check
again" with Node installed; a resume refused while offline keeps the interrupted line; "About
Peroun shows 1.3.1" at its end.

## Final review (before the dry run)

Four reviewers, fresh: **UI** (lanes B and D against the spec, accessibility, budgets), **core**
(lanes A and C; the Review Focus; clippy; the Windows build), **spec** (the spec, the plan, the
tasks, the record and the README against what was built; product-name sweep), **security** (A4's
environment on every call, the sidecar's included and its launch limits (DR5); consent before
every program a connection runs (DR3); the tab keys (DR2); the fixed config's link, mode and
read-back rules (DR10); A6's link-safe removal with DR7 and DR9; the chat sign-in refusal and a
deleted connection's resume (DR4); L9's hostile files; L10's zeroing). One wave of
fixes; a re-review of what changed.

## Release

- Gates on `lane/p14-int`: `cargo xtask check`, `cargo xtask linux`, `cargo xtask windows-check`,
  each with result and duration; the hosted runners' results.
- Bundle table: the first chunk within 173,610 B over 1.3.0's 173,202 B; every grown chunk
  against its budget; no lazy chunk without one. Binary table from the published installers
  (file sizes only; nothing run).
- Product-name sweep over every line added since `e8de4e0c` (`release/1.3.0`).
- `brew style` on the rendered cask on a machine with Homebrew's gems, or left to the owner.
- `docs/verification/plan-14.md` in `plan-13.md`'s shape, with "Dependency updates", "Known limits"
  (the five rows without a kind and why, Windows, a connection's past sessions, `kimi`'s status
  reading the config entry, the rule-5 re-probe on a row's version bump, a token refresh during a
  `codex-acp` run not observed, `codex`'s tool-server sign-in store not forced; each of the eleven
  Minors removed from 1.3.0's list with the fix commit), "Rulings", "Release" and the owner's steps
  after the check (1.3.0's steps first, then 1.3.1's).
- `cargo xtask changelog 1.3.1`; fragments deleted; version 1.3.1; `cargo xtask tasks`; P14-S1 to
  P14-T07, P14-T01 and P11-T10 done.
- Commits on `lane/p14-int`: `test(P14-T07): cross-lane release tests`, `docs(P14-T07): Plan 14
  verification, manual checks and README`, `chore(P14-T07): release 1.3.1`.
- Push as P13-T11 did: `release-dry/1.3.1`, the dry run watched, that branch and the finished
  `ci/p14-*` branches deleted by full ref; then `release/1.3.1`, tag `v1.3.1` ("Peroun 1.3.1"),
  the tag pushed; watched until published as a pre-release and `releases/latest` still answers
  v1.2.0. `curl`, unauthenticated, at most one request every 2 minutes; no `gh`.
- No macOS runner: wait until `SHA256SUMS` answers 404, delete the tag and push it again on the
  same commit. A fix after publishing is 1.3.2.

## Steps

- [ ] The bot's pull requests listed, merged and adapted; gates; bundle and binary tables.
- [ ] Browser checks; one wave of fixes; shots again.
- [ ] Cross-lane tests, green, on the hosted runners too.
- [ ] README line; `plan-14.md`; P2-T16 list; `CONTEXT.md`; the 1.3.0 spec's Q1 line.
- [ ] Final review (UI, core, spec, security), one wave of fixes, re-review.
- [ ] Changelog and version; task statuses; the three commits.
- [ ] Dry run; `release/1.3.1`; tag; workflow; pre-release read back. Report the branch, the tag,
  the release page, the installers and the bot pull requests to the owner for the check.
