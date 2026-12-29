---
id: P10-S1
title: "Release 1.1 probe"
plan: plan-10-release-1-1
status: todo
depends_on: [P9-T16]
test_commit: null
feat_commit: null
---

# P10-S1: Release 1.1 probe

Lane 0, first, on `main` at `9310764b`. Plan: `docs/plans/plan-10-release-1-1.md`; spec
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

## Checklist

### M1: room in the first chunk

Build the UI on `main` and measure the first chunk by the gate's measure (the design: 172,671 B;
172,660 B by `gzip -9`). Then, in a scratch copy, add P10-T02's wires as its task file describes
them (the `api.ts`, `editorApi.ts` and `agentsApi.ts` wrappers, the store's `retargetViewer`,
`dirty.move`, `repoSignal`, `terminalTargets`, the `mcpWatch` move, the `noteAuth` and
`releaseTerminal` calls, the `saveAs` key) and measure again. Record both, P10-T02's own cost, and
the room left under 173,610 B for the lanes' 600 B; if it is less, measure the next candidate to
move out of the first chunk (as Plan 9's probe did for the Markdown syntax extensions) and name it.

### M2: lazy chunks

On the scratch build: every chunk the spec's Budgets table names, its size and its budget; confirm
or amend each, and name a budget for any shared chunk the planned imports make (measure + 512 B,
rounded up to a KiB), for instance `ContextMenu` once the Changes view imports it.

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
setting, and for each system whether links go to the Trash or are refused.

### E2: no-replace renames

On macOS and in the Linux container, in scratch folders: `renamex_np(RENAME_EXCL)` and
`renameat2(RENAME_NOREPLACE)` through `libc` from the lock, onto an existing file and folder, and a
case-only rename on a case-folding volume (macOS) through the temporary name. Record the error
codes. Windows' `MoveFileExW` is read from its documentation; its test runs on the hosted runner.
