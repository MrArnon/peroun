---
id: P13-S1
title: "The probe: keep-awake, Node paths and other agents' documentation"
plan: plan-13-release-1-3-0
status: done
depends_on: []
test_commit: null
feat_commit: 61405254796226b0ba19dfae126f2962c980e65b
---

# P13-S1: The probe

From `lane/p13-int`, beside P13-T02. It measures what reading cannot settle for keep-awake and
Node, reads the other agents' documentation, and hands the controller a report,
`/tmp/peroun-briefs/p13-s1-report.md`; the controller writes the spec's
"From the probe" amendments from it. Nothing is committed to the product; probe scripts live in
`/tmp/peroun-p13-probe/`.

## Rules (binding, ruling R8)

P13-S1 installs nothing and runs no other agent's program (not even one already present). Part 1
reads public documentation and source only (no copying; AGPL and GPL source skipped) and records
findings for the later plan of P11-T10; no agent passes in 1.3.0. Parts 2 and 3 run as written:
the only runs are the keep-awake holds (at most 10 s each) and reading files.

## 1. Other agents: documentation findings (kept for P11-T10)

For each row of `crates/peroun-agents/src/rows.rs` (`codex-acp`, `gemini`, `copilot`, `opencode`,
`qwen`, `vibe-acp`, `kimi`), from its documentation and source:

- the variable or argument that moves its configuration and sign-in folder (HOME, USERPROFILE
  and the XDG base variables do not count);
- where it keeps a credential when the system's credential store is available, and any
  documented variable that forces file storage in the folder (`fixed_env`);
- every variable it reads for credentials, endpoints, providers or folders (`clear_env`
  candidates);
- its sign-in, status and sign-out commands or ACP methods, as documented.

## 2. Keep-awake (spec K2), without sleeping the machine

Each hold at most 10 s, then released and checked released:

- macOS: a small Rust or Swift script creating `PreventUserIdleSystemSleep` and
  `PreventUserIdleDisplaySleep` assertions by name; `pmset -g assertions` shows each while held
  and not after; the process's exit releases them.
- Linux (the `cargo xtask linux` container): whether `systemd-inhibit` exists, what
  `--no-ask-password
  --what=idle --mode=block
  cat` (stdin a pipe closed after 10 s) does without a logind (exit code, message), and `systemd-inhibit
  --list` where a logind runs. Report what a hosted Linux runner has.
- Windows: reading only — the `windows` crate's `SetThreadExecutionState` signature under the
  `Win32_System_Power` feature at the locked version; the hosted runner's check is the lane's.
- The quit reason (spec Q1): read tao's macOS and Windows sources in the cargo registry: whether
  an exit from a logout or shutdown (the quit Apple event, `WM_QUERYENDSESSION`) can be told
  from Peroun's own quit paths without a new crate; Linux's session end likewise.
- The notification plugin's sound (spec C4): read `tauri-plugin-notification` 2.8.x's desktop
  source in the cargo registry: what `.sound(None)`, `.sound("default")` and no call do on macOS,
  Windows and Linux (the toast's silent flag, the sound hint).

## 3. Node paths (spec N1)

- The folders each version manager uses today (volta, nvm, nvm-windows, fnm, mise, asdf,
  nodenv, n, Scoop, winget's `OpenJS.NodeJS.LTS`), from their own documentation read as text;
  any folder the spec's table misses or names wrong.
- For each shim folder (`volta`, `mise`, `asdf`, `nodenv`): whether `node --version` run from an
  empty folder fetches anything when no version is pinned or the pinned one is missing (its
  documentation and source). A shim found fetching leaves N1's folder list, or is read behind to
  the real binary, in the probe amendment.
- `node --version`'s output form across 20, 22, 24 and 26 (from the project's changelog text).
- Whether Homebrew casks accept `depends_on formula: "node"` with `depends_on macos: :sonoma` in
  one cask (`brew style` on a copy in `/tmp`, only if brew is present; no install).

## Report

One section per part above; a per-agent findings table (no verdict); the
observed commands with their outputs trimmed; every deviation from the spec named with the
passage it changes. Under 250 lines.
