---
id: P10-S1
title: "Release 1.1 probe"
plan: plan-10-release-1-1
status: done
depends_on: [P9-T16]
test_commit: 8aad30fdc114374dd1f80134c6ea291534ef9aa7
feat_commit: 5c31bc58738ff4d19fe78b421569fe900d5dcfad
---

# P10-S1: Release 1.1 probe

Lane 0, first, on `lane/p10-design` (from `main` at `9310764b`). Plan:
`docs/plans/plan-10-release-1-1.md`; spec
`docs/specs/2027-01-05-release-1-1.md`. Plan 10 leans on facts that decide the interfaces the blind
tests use: how much room the first chunk has, what the `trash` crate does on each system, what git
prints when hooks, pushes and pulls fail, how the default agent reports a plugin's server, what the
protocol's account requests look like, and whether the terminal library keeps its screen when its
element moves. The design read or measured some of them once (the spec's Research); this probe
measures them again in its own scratch folders, checks the rest, makes the synthetic fixtures the
lanes share and applies its rulings.

**Files:** `docs/spikes/s13-release-1-1-probe.md` (S13, the next free spike number);
`fixtures/release-1-1/**`, each file described in `fixtures/release-1-1/README.md` with the script
that made it: `git-failures.json` (git's output, made synthetic, for a failing `pre-commit`,
`commit-msg` and `pre-push` hook, a rejected non-fast-forward push, a pull that cannot
fast-forward, a refused credential prompt, a switch over local changes and a time-out with a lock
left), `mcp-frames.json` (the `ready` frames and status answers for a plugin's server that fails,
then reconnects), `account.json` (the protocol's `auth/status`, `logout` and a terminal method as
the schema gives them); scratch under `spike/p10/` (ignored) or `/tmp/peroun-p10/`; with the
rulings, the spec's "Amendments from P10-S1", the plan and the task files they touch; the rows that
need a real desktop in `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md`.

## Rules

1. Plan 8's P8-S1 Rules 1 to 6 hold unchanged: synthetic content only, measurements first, the
   owner's configuration never read or written (every process with `HOME`, `CLAUDE_CONFIG_DIR`,
   `XDG_*`, `GIT_CONFIG_GLOBAL`, `APPDATA`, `LOCALAPPDATA` and `USERPROFILE` under
   `/tmp/peroun-p10/<case>`, `GIT_CONFIG_NOSYSTEM=1`, deleted after; the names-only evidence check
   before and after), no model or account reached (the fake model service on `127.0.0.1`, a made-up
   key), the installed agent only, the versions recorded.
2. **Never the owner's Trash.** E1 runs the `trash` crate only in the Linux container with a
   temporary home; on macOS it reads the crate's source and its documentation and records the
   method, and the real macOS and Windows runs happen on the hosted runners in P10-T08's tests.
3. Nothing is shown on the owner's desktop: no dialog, no application started, no app window, no
   visible browser, no built app binary run; E6 and E7 run in the test browser driver's headless
   engines.
4. Nothing installed globally; scripts, crates and outputs stay under `/tmp/peroun-p10/` or
   `spike/p10/`; no network beyond the crate registry for E1's scratch build and the protocol's
   published schema for E5.
5. **Never an account, a keychain or a browser** (E12). The agent program's login, status and
   logout run only in the Linux container, with a temporary home and an empty
   `CLAUDE_CONFIG_DIR`, `BROWSER` set to a script that records its argument, and the login stopped
   as soon as it prints an address; on macOS and Windows only `--help` runs, and the rest is read
   from the program's shipped code, never run against the keychain or the credential store.

## Checklist

### M1: room in the first chunk

Build the UI on `main` and measure the first chunk by the gate's measure (the design: 172,671 B;
172,660 B by `gzip -9`). Then, in a scratch copy, add P10-T02's wires as its task file describes
them (the `api.ts`, `editorApi.ts` and `agentsApi.ts` wrappers, the store's `retargetViewer`,
`dirty.move`, `repoSignal`, `terminalTargets`, the `mcpWatch` move, the `noteAuth` and
`releaseTerminal` calls, the `saveAs` key) and measure again. Record both, P10-T02's own cost, and
the room left under 173,610 B for the lanes' 720 B. Then add to the scratch copy a prototype of
each lane's first-chunk part (spec, Budgets, "Room first": E's park and drop skip, H's fold reading,
I's tight step, measure and paste, J's store fields, K's target test, L's grouping key) and measure
each. Name the moves that make the sum fit with 1.5 KB of reserve (first candidate: the Markdown
syntax extensions loaded after the first paint, as Plan 9's probe measured), each with its size.

### M2: lazy chunks

On the scratch build: every chunk the spec's Budgets table names, its size and its budget; confirm
or amend each, and name a budget for any shared chunk the planned imports make (measure + 512 B,
rounded up to a KiB), for instance `ContextMenu` once the Changes view imports it, `StepStatus`
(shared by `ChangesView` and `SourceControl`), and the growth of the `dirty` chunk from `move`.

### E1: the Trash

Add the newest `trash` release at least 14 days old to a scratch crate under `spike/p10/`; record
its version, licence, default and needed features, and every crate it adds to the lock with its
licence; run `cargo deny check licenses` in that scratch crate with the repository's `deny.toml`
copied in. Read its source: the macOS method (the system library's file manager call, not scripting
the file manager app; how `DeleteMethod::NsFileManager` is chosen), Windows (the shell's file
operation), Linux (the freedesktop Trash, a disk without a `.Trash` folder); what each does with a
symbolic link (the link or its target). In the Linux container with a temporary `HOME`, trash a
file, a folder, a link to a file and a link to a folder, and a file on a `tmpfs` with no Trash, and
record what ends up where. Rule the version and features P10-T02 adds, `SystemTrash`'s macOS
setting, and for each system whether links go to the Trash or are refused, and whether the file
manager's "Put Back" works for what it trashed (on macOS the chosen call gives none).

### E2: no-replace renames

On macOS and in the Linux container, in scratch folders: `renamex_np(RENAME_EXCL)` and
`renameat2(RENAME_NOREPLACE)` through `libc` from the lock, onto an existing file and folder, and a
case-only rename on a case-folding volume (macOS) through the temporary name. Record the error
codes. Windows' `MoveFileExW` is read from its documentation; its test runs on the hosted runner.

### E3: git's steps

With the installed git and a temporary home, in scratch repositories and local bare remotes:

- hooks: a `pre-commit` that prints to both streams and exits 1, a `commit-msg` that exits 1, a
  `pre-push` that exits 1, each also through `core.hooksPath`; record git's exit code and output
  order with standard output and error read together, and whether git itself names the hook;
- `git commit -F -` with the message on standard input, with and without `--amend`; an empty
  message; a commit during a merge (`MERGE_MSG`);
- `git push` refused as non-fast-forward; `git push --set-upstream origin HEAD` on a new branch;
  `git pull --no-rebase --ff-only` with `pull.rebase=true` and `pull.ff=false` set (does it still
  fast-forward only), and on a diverged branch;
- a credential prompt refused with `GIT_TERMINAL_PROMPT=0`: a fake HTTP server on `127.0.0.1` that
  answers 401, git's exact lines and how fast it fails;
- `git switch` over local changes that would be overwritten; `git check-ref-format --branch` on
  good and bad names, one starting with `-`;
- `git apply --cached`, `--cached -R` and `-R` of one hunk cut from `git diff`'s own text, with
  and without "\ No newline at end of file", and of a hunk whose file changed since;
- a hook that sleeps 60 s run through `process-wrap`'s process group, stopped after 2 s: whether
  the hook's own child ends too, and whether `index.lock` stays;
- the time of a commit with a trivial hook and of a push to a local bare remote, for the tests'
  margins;
- SSH: a failing fake `GIT_SSH_COMMAND` printing "Permission denied (publickey)", "Host key
  verification failed" and a passphrase question, with `SSH_ASKPASS_REQUIRE=never` and standard
  input closed in a new session: git's lines and that nothing waits;
- `git switch --end-of-options <name>` accepted or not; the side order of `git rev-list
  --left-right --count @{upstream}...HEAD`; `GIT_NO_LAZY_FETCH` in the installed version (2.45 or
  later) on a partial clone.

Write `git-failures.json` from these, every path and name made synthetic. Rule the hook-naming
rule P10-T04 uses (the hooks present before the step, and git's own lines if it names them), the
pull flags, and the sign-in line's trigger.

### E4: a plugin's server in the default agent

With the installed agent through the agent library, a temporary home and config folder, a made-up
key and the fake model service, a synthetic plugin (`scripts/make-marketplace.mjs`, as Plan 3's
probe did) whose server exits 1 until a flag file exists: record the `ready` frame's
`mcp_servers` names and statuses (the design expects a plugin-prefixed name), `mcpServerStatus`
before and after the flag file and a reconnect, and whether a later `ready` frame (a second turn)
carries the status of that moment or of the start. Also whether the agent has a setting or variable
that keeps
it from the system keychain, and what it answers as signed in with a made-up key only. Then the
owner's case: two sessions with the
server failed and a reconnect in one, with what each session's status answers after. Write
`mcp-frames.json`. Rule P10-T16's
recheck delays if the agent's own retry is faster or slower than 3 s.

### E5: the protocol's account requests

From the protocol's published schema at the newest library release at least 14 days old: the
exact shapes of `auth/status`, `auth/status_update`, `logout`, the `auth` capability object (its
`status` and `logout` fields), terminal methods (`type`, `args`, `env`) and
`clientCapabilities.auth.terminal`, and whether each is marked stable or unstable. Write
`account.json`. If `auth/status` or `logout` is unstable, rule whether P10-T12 still sends it
only to an agent that declares it (the design's choice) or leaves it out, and amend the spec.

### E6: moving a terminal's element

In both headless engines, with the repository's terminal library version: open a terminal in one
element, write a prompt and coloured text, move its element (`term.element`) into another parent,
fit it and read the screen's rows and the renderer's first cell colour; then the same after 10 s
parked in a hidden holder. Rule the park's limit and that no redraw is needed.

### E7: drops over a terminal, and file links

From the framework's documentation and source and the existing `PaneDrop.tsx`: the drop event's
position units on each system (physical pixels divided by the device ratio, as today), and that the
terminal element under the pointer can be found from it; and whether the terminal library's paste
honours bracketed paste. Rule P10-T11's hit test. Then, with the repository's Markdown parser, the
`href` it gives for synthetic targets: `/a/b c.md` written plainly, `<…>`, `%20`, `file:///…`,
`~/…` and `C:\…`, so P10-T17's `parseLinkTarget` takes what the parser really hands it.

### E8: keys and menus

Whether ⌥⌘N, ⇧⌥⌘N, Alt+N, Alt+Shift+N, F2 and ⇧⌘S or Ctrl+Shift+S clash with the tree's
type-ahead, the app menu's items and access keys, dead keys and AltGr layouts, from the menu code
and `keyboard.ts`; rule the keys or amend them.

### E10: the agent's hooks for terminal attention

With the installed agent in a temporary home and config folder, a made-up key and the fake model
service: a `Notification` hook and a `Stop` hook whose command writes its own arguments, its
environment's `PEROUN_TERMINAL_TAB` and `PEROUN_SESSION` (the probe sets both when it starts the
agent; A55, A57) and the time to a scratch file; record when each fires (a
permission prompt, a question, an idle wait, a finished turn), what it gets on standard input, that
a hook printing nothing and exiting 0 adds nothing to the conversation, and how long the agent
waits for it. Then add and remove the two entries through Plan 8's hook editor (`hook_edit_with`,
`hook_remove_with`) on the scratch settings and record the exact JSON written and that removal
leaves other hooks byte for byte. Rule the entries' shape for P10-T22.

### E11: where the session groups come from

From Peroun's own index on this machine (its database, read-only, names and counts only, never a
session's content): for each group the session list shows today, its label, the number of sessions,
how many have `projectCwd` different from `cwd`, and the state the new rule (A37, A38) gives each;
record counts and the kinds of folder (temporary, gone, a subfolder of a known folder, elsewhere),
never a path. Rule whether anything is left that the new grouping does not explain.

### E12: the default agent's account commands (item 20)

Against the installed agent program, version recorded, under Rule 5:

- **Commands.** Which login, status and logout commands exist (a subcommand or the interactive
  `/login`), their options (one per account choice, for example a subscription, an organization's
  sign-in and a developer console), their exit codes, and whether each runs without a terminal or
  needs a pty.
- **What login prints**, line by line, ANSI removed: the choice menu's exact text and the keys that
  pick each entry, the address line (its pattern; the address itself replaced), any "paste the
  code" prompt, the success and failure lines; whether the program opens the browser itself and
  what stops it (a `BROWSER` value, an option); how long it waits.
- **What status prints** signed out (and, from the code, signed in): the fields that give the kind
  of account, and whether it has a machine-readable form.
- **The configuration folder.** That `CLAUDE_CONFIG_DIR` moves the login's credentials (the
  credentials file's path in the container; from the shipped code, the macOS keychain entry's
  name and whether it changes with the folder, A68; the Windows store), the user settings it reads
  and the transcripts (`<folder>/projects`, A66).
- **The not-signed-in signal.** A session started through the sidecar with the empty folder and
  the fake model service: the event or error the SDK gives, so the claude backend can emit
  `authRequired { account }` (A59) on that alone; whether it comes before any model request; what
  becomes of the first message sent with the start (returned through `promptsReturned`, kept, or
  lost), so A69 can send it after the sign-in; and, from the shipped code, that macOS and Windows
  report it the same way.
- **Peroun's seams.** In Peroun's code: the session index's and its watcher's root (A66), where a
  session's connection is recorded, and how `resume_spec` gets a connection's environment.

Rule the recognised versions, the menu and address patterns, the keys and options per choice, the
browser rule and A68, and write `fixtures/release-1-1/account/` (the recorded lines per case,
addresses `https://example.invalid/…`) for P10-T24's fake program.

### E8b: Save As's dialogs

From `rfd`'s source as locked: whether each backend (macOS, Windows, the toolkit's and the desktop
portal's on Linux) asks before returning an existing file; rule A21.

### E9: rows for a real desktop

Every check that needs a real window or the owner's machine, as rows of P2-T16's "Release 1.1" list:
a commit and a push with the owner's own hooks and credential helper (macOS keychain, Windows
credential manager), a push to a remote that needs a sign-in, a pull, branch switching; a discard
and a delete found in the system's Trash and dragged back; a rename of a file open with
unsaved text; Save As over an existing file; a terminal moved between panes; a file dropped from the
system's file manager on a terminal in each shell, PowerShell and cmd tabs included on Windows; sign
in and out of an other agent, a terminal
sign-in; the plugins marker after a reconnect; four panes at 900×700; a paste of text and an image
from a browser; a reply's file links of every form (a labelled Markdown link to a file in another
known folder, a bare `file://` URL, a `~/` path) clicked in the real app; an agent in a terminal
tab, with the hooks on, waiting and finishing, with Peroun in front and behind.

## Steps

- [x] M1, M2.
- [x] E1 to E3 in scratch folders and the container; E4 with the agent in a temporary home; the
  fixtures.
- [x] E5 to E8 and E8b from the schema, source, documentation and the headless engines; E10 with
  the agent in a temporary home; E11 from the index, read-only; E12 in the container.
- [x] The spike document; the rulings into the spec, the plan and the task files; P2-T16 rows.
- [x] `cargo xtask tasks`, `cargo xtask check --fast`; commit `docs(P10-S1): …` and
  `test(P10-S1): fixtures …`.
