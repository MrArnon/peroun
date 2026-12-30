---
id: P11-S1
title: "Release 1.1.1 probe"
plan: plan-11-release-1-1-1
status: done
depends_on: [P10-T19]
test_commit: 4e732d71b48d6acd51b96df26687482da1ac41aa
feat_commit: b43ddd66a7051daa25077a2ab090000c6e919d1d
---

# P11-S1: Release 1.1.1 probe

Lane 0, first, on `lane/p11-design` (from `release/1.1.0`'s head `5eec7046`). Plan:
`docs/plans/plan-11-release-1-1-1.md`; spec `docs/specs/2027-01-12-release-1-1-1.md`. Plan 11
leans on facts no reading of Peroun's code settles: why the owner's sign-in stayed at the agent's
paste prompt after the browser said it had finished, what the agent's login prints and hands the
browser and when, how its paste prompt and its success show in pipes and in a pty, what its help
and status say across versions, and what its `mcp login` takes. This probe measures them in its
own scratch folders, makes the synthetic fixtures the lanes share and applies its rulings.

**Files:** `docs/spikes/s15-release-1-1-1-probe.md` (S15, the next free spike number);
`fixtures/release-1-1-1/**`, each file described in `fixtures/release-1-1-1/README.md` with the
script that made it: `account/help-<version>.txt` (`auth --help` and `auth login --help`),
`account/login-pipes.txt` (the login's lines, in order, with their timing in milliseconds) and
`account/login-pty.txt` (the raw bytes, escapes included, with their timing),
`account/handback.json` (the fake hand-back's answer and what followed),
`account/code-refused.txt`, `account/status-*.json`, `mcp/help.txt`, `mcp/login-*.txt`; every
address replaced by `https://example.invalid/…`, every state, code, port and path by obvious fakes
(`FAKE_STATE_0000`, `FAKE_CODE_0000`, port `1`); scratch under `spike/p11/` (ignored) or
`/tmp/peroun-p11/`; with the rulings, the spec's "Amendments from P11-S1", the plan and the task
files they touch; the rows that need a real desktop in
`docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`.

## Rules

The spec's Amendments from the design review (A5, A11, A13, A16, A17, A18, A26, A33, A35, A36,
A39 to A41, A46, A49) are part of this file. Where a measure below decides a rule, the spec already
holds the safe default P11-T02 freezes; the ruling replaces it only as the amendment says.

1. P10-S1's Rules 1 to 4 hold unchanged: synthetic content only; measurements first; the owner's
   configuration never read or written (every process under `env -i` with `HOME`, `USERPROFILE`,
   `CLAUDE_CONFIG_DIR`, the four `XDG_*` folders, `APPDATA`, `LOCALAPPDATA`, `TMPDIR` and
   `CLAUDE_CODE_TMPDIR` under `/tmp/peroun-p11/<case>`, deleted after; the names-only evidence
   check of the owner's agent folder before the first run and after the last: the same top-level
   names, the same SHA-256 of the list, no new `projects/` entry, and the size and modification
   time of the owner's top-level agent file beside it, no content read); nothing installed globally;
   nothing shown on the owner's desktop.
2. **The sandbox P10-S1 used after its Rule 5, for every agent run on macOS:** `sandbox-exec`
   denying every outbound connection but `localhost`; the owner's `~/.claude`, `~/.claude.json`,
   `~/.config`, `~/.npmrc` and `~/Library/Keychains`; the security server's services, so no
   keychain is read or written; the notification and window services; and the launch services, so
   `open` starts nothing and no browser opens. The traffic, update, telemetry, error-report,
   survey and marketplace switches on; the proxies at the closed port `127.0.0.1:9`; `BROWSER` a
   script that records its argument and exits 0. The same runs in the Linux gate's container
   (`peroun-linux`) with a temporary home and the same variables, and always with `--network none`
   (loopback only): the fakes start inside the same container, packages are fetched before and
   outside any run, each run's record names the network mode, and one check run shows that an
   outbound connect fails.
3. **Never a real sign-in, never a paid model, never an account.** A login runs only until its
   address shows, or against Peroun's fakes: a fake hand-back to the agent's own `localhost`
   listener and a fake pasted code, both with outbound connections denied, so no exchange reaches
   any service. No credential is written anywhere; a run that would write one fails inside the
   sandbox. Sessions run only against the fake model service on `127.0.0.1` with a made-up key.
   The one exception: E8's fake token from Peroun's own fakes, written only inside E8's case
   folder in the network-less container and deleted with it.
4. **Versions.** The installed agent program (by `--version`, the path as `find_claude` resolves
   it), 2.1.358 (1.1.0's one known version) and the newest published, the last two fetched with
   `npm pack <package>@<version> --ignore-scripts`, with `npm_config_cache` and `HOME` under
   `/tmp/peroun-p11/versions/`, the tarball's integrity checked against the registry's, unpacked
   with `tar`, and run only under Rule 2; a version that needs an install script or a download to
   run is recorded as not probed (the help words then rest on the versions that ran and the
   shipped code; three stays the target). No other network than that registry fetch.
5. Every server started is stopped; every scratch home is deleted; the record names each run's
   case folder, version, system and duration.

## Checklist

### M1: room in the first chunk

Build the UI at `5eec7046` and measure the first chunk by the gate's encoder (the 1.1.0 record:
169,600 B). In a scratch copy add P11-T02's parts (the `ContextMenu` checkbox kind, the limit
constants) and lane E's first-chunk part (the stored list's read, the right-click wire, the lazy
menu's import); measure each. Record the room left under 173,610 B after the spec's allowances
(100 B and 300 B), and name the trim if a part is over.

### M2: lazy chunks

On the scratch build: `AccountSignIn`, `ProfileForm`, `ContextMenu`, `otherFolders`,
`mcpRecheck`, `ExtensionsView`, `SettingsView` with prototypes of the lanes' changes, and the new
`SignInGuide` and `activityMenu`; confirm or amend each budget of the spec's Budgets table (a new
budget is the measure + 512 B, rounded up to a KiB).

### E1: the login's two addresses (items 1, 4)

For each version, on macOS under the sandbox and in the container, `auth login` (and each choice
option its help lists) in pipes: record the lines in order with their timing, the argument
`BROWSER` received, and how it differs from the printed address (`redirect_uri`, the port, the
state, anything else). Record when the agent prints the address and when it calls `BROWSER`, what
it does when `BROWSER` exits other than 0 or is unset (in the sandbox `open` is denied), and
whether it ever prints the automatic address, and the exact words it prints when it could not open
the browser (for the `noBrowser` sign, A35). Stop each run at its paste prompt.

### E2: the paste prompt in pipes and in a pty (items 1, 2)

The same login under a pty (a scratch pty helper in `/tmp/peroun-p11/`): the prompt's exact
words and whether it ends its line; what the agent does on a key, on an empty line, on Ctrl+C;
whether the pty changes what it prints or how it waits (an interactive screen, a different
prompt). Record the words for each version: they become the spec's paste-prompt pattern.

### E3: the stuck sign-in (item 3)

Against R1's candidates, each with outbound connections denied, so no exchange succeeds:

- **H1.** Read the automatic address's `redirect_uri` port and state from `BROWSER`'s argument,
  then request `http://localhost:<port>/callback?code=FAKE_CODE_0000&state=<that state>` with
  `curl`: record the answer the browser would get (status, `Location`) and when, relative to what
  the agent does next (its lines, whether it exits and with what code, how long it waits; watch
  60 s). Does the browser get "success" before the agent has finished?
- **H2.** The same in a pty (E2's helper), with the environment a sign-in tab gets (H4's): does
  the agent take the hand-back while its prompt waits, or only after a key?
- **H3.** Start a login, stop its process group after its address (as 1.1.0's fallback does),
  start a second, then hand back to the first's port: record what the browser would see. Then two
  terminal-style logins (pty) one after the other, the first left running.
- **H4.** The login with the environment a 1.1.0 sign-in tab gets (`account::run_env_with` and
  `PtyHub::open_command`'s, built from synthetic values): any difference from E1's run.
- **A pasted code.** Write `FAKE_CODE_0000#FAKE_STATE_0000` and a line end into the waiting
  prompt, in pipes and in a pty: what a refused code prints, whether the agent prompts again or
  exits, and with what code. Record the code's shape from the shipped code (its characters, its
  length) for `ACCOUNT_CODE_MIN` and `ACCOUNT_CODE_MAX`; from E1 and the shipped code, whether
  every page that can show a code carries the printed address's `state` (A41); what the agent
  prints after a code while it exchanges it (progress lines without a line end, A36); and the
  error lines it prints after a hand-back that fails (A49).
- **The status beside a waiting login.** `auth status` every 5 s beside a waiting `auth login` in
  the same folder: its duration, whether it disturbs the login, and which files it touches (names
  and SHA-256 in the temporary folder), for the spec's poll (A13).
- From the shipped code (the agent library's readable code, as P10-S1 read it; the program's own
  bundle where its text is readable), the success line the login prints and what it writes when
  it has signed in.
- **What the sandbox hides.** A credential-store write that waits on a prompt cannot be seen
  here (the security server is denied); the ruling says "not reproduced" for it and P2-T16 gains a
  row that checks it on a real desktop.

**Ruling:** name the cause (H1 to H4, or another) with the evidence, the fix **for both routes**
(the hidden run and the core's sign-in tab) and the task that makes each (P11-T03 for the core,
P11-T04 for the page, the orchestrator with P11-T02 for `pty.rs` or `crates/**`), the tests that
show the cause on each route, the signs of a refused code, and the code's shape (whether it reads
`<code>#<state>`, for the spec's A3, and whether a page with another state can show one, A41),
the post-code progress lines (A36) and the hand-back's error lines (A49). If no candidate
reproduces, the ruling says so, and the
status poll of the spec's Section 1 is the fix that ends a sign-in the agent finished without
reporting it. The spec's A18 table says what each other result changes.

### E4: the status's fields (item 5)

For each version, `auth status` (and `--json` where its help lists it) signed out, with a made-up
key, and with an unreadable folder: the exit code, the JSON's fields and their types, and, by
names and SHA-256 in the temporary folder, whether it writes the configuration. A version with no
`loggedIn` stays "Unknown" (a known limit). From the
shipped code: the values of `authMethod` and `subscriptionType` after a browser sign-in of each
kind, for the kind the row shows.

### E5: the help's words across versions (item 1)

`auth --help` and `auth login --help` for each version: how `login`, `status` and `logout` and
the choice options are listed; the words the spec's help check matches, so that all three versions
pass it and a program without `auth` (a stand-in script printing another tool's help) does not.
Also whether `/login` exists in the interactive agent of each version (its help or shipped code),
for the terminal of the spec's Section 3; and the cold (first run after the package lands) and warm
durations of each help run, per version and system, for `ACCOUNT_HELP_MS` (A17, A46).

### E6: an account connection's status in an empty folder (item 6)

`auth status` with `CLAUDE_CONFIG_DIR` an empty folder: what it writes there (names only), how long
it takes, whether it asks anything; and the names `auth login` writes into an empty folder before
its prompt and after E3's fake hand-back (A16). This confirms the spec's "an empty folder reads Not
signed in
without a run".

### E7: an MCP server's sign-in (item 7)

In a case folder with a configured HTTP server on `127.0.0.1` (a fake that answers 401 with
sign-in metadata pointing at another fake on `127.0.0.1`), a plugin's server from P10-S1's
one-plugin marketplace script, and a local stdio server: `mcp --help`, `mcp login --help` where it
exists, and `mcp login <name>` for each, stopped at its address or its answer. Record whether the
command exists in each version, which names it takes (the plugin form `plugin:<plugin>:<server>`
included), what it prints for a stdio server, its exit codes, and whether `ExtensionsCore`'s
`Name::parse` would accept each name.

### E8: a reconnect after a sign-in elsewhere (item 8)

Time box 2 hours. In the container: a session through the agent library against the fake model
service, with E7's HTTP server listed `needsAuth`; then a second agent process completes E7's
login against the two fakes on `127.0.0.1` (a fake sign-in: no real account, no real service),
which stores the fake token in that temporary folder; then, in the first session, the status, and
the status after `reconnectMcpServer`. Record whether the session sees the sign-in without a
reconnect, with one, or not at all, and, with the `BROWSER` recorder and the launch services
denied, whether a reconnect of a server that still needs sign-in opens a browser: in the
container every exec of `open`, `xdg-open` and `wslview` through recording shims on `PATH` beside
the `BROWSER` recorder; on macOS, a reconnect under Rule 2's sandbox with its launch-services
denials recorded; and the shipped code's opener path. Any sign of an opener counts as "opens a
browser" (A39). If the
fake flow does not complete in the time box, read the
rule from the shipped code and say so in the ruling. **Ruling:** `AUTO_AUTH_RECONNECT` stays
`false` (the default: Check now and a sign-in tab's end only) unless every sign above shows no
opener, when it is set on with A43's spacing; if a session never sees a sign-in made elsewhere,
A18's line for that case.

### E9: the clipboard and the real-desktop rows (item 2)

In both headless engines of the test browser driver (the engines the 1.1.0 headless round used, or
fetched with the driver's browsers path under `/tmp` or `target/`), on the demo build: whether
`navigator.clipboard.readText()` answers with the permission granted and refuses without it, so
the page's fallback (the field takes the focus) is tested; the rows a real desktop must check (the
Paste button in each system's webview; the guide beside a terminal; the activity bar's right click)
go in P2-T16 as a "Release 1.1.1" list.

## Rulings

Each ruling goes in the spec's "Amendments from P11-S1" as S1, S2, … with what it changes, and
into the plan and the task files it touches, before P11-T02 starts. At least: the paste-prompt
pattern (E2, E5), the help words (E5), the status fields and kinds (E4), item 3's cause and fix
(E3), pipes or a pty for the hidden run (E2, E3), the code's shape (E3), the empty-folder rule
(E6), the MCP sign-in route and names (E7), the reconnect trigger and `AUTO_AUTH_RECONNECT`
(E8), the no-browser words (E1), which pages carry the printed state (E3), the post-code and
hand-back lines (E3), the help's durations (E5), the budgets (M1, M2).

## Steps

- [x] The names-only evidence check of the owner's agent folder; M1, M2.
- [x] E1 to E9 under Rules 1 to 5; the fixtures with their README.
- [x] The record `docs/spikes/s15-release-1-1-1-probe.md` (isolation, versions, measurements,
  experiments, rulings) and the evidence check again.
- [x] The rulings applied to the spec, the plan and the task files; P2-T16's list.
- [x] `cargo xtask tasks`, `cargo xtask check --fast`; commit
  `docs(P11-S1): record the 1.1.1 probe and apply its rulings` and `test(P11-S1): the probe's
  fixtures` (fixtures only).

## Record

Done on 2026-12-30: the fixtures (`test(P11-S1)`, `4e732d71`), the record
`docs/spikes/s15-release-1-1-1-probe.md` (`docs(P11-S1)`, `b43ddd66`), the merge of
`lane/p11-design` at `992b0654`, and the rulings P1 to P15 in the spec's "Amendments from
P11-S1", the plan and the task files P11-T02 to P11-T06, P11-T08, P11-T09 and P2-T16
(`docs(P11-S1): amendments`). The rulings are named "P" so that they do not read as this task's
own id. Four versions ran (P15); the deviations from the Rules are listed in the record's
Isolation.
