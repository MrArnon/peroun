---
id: P13-S1
title: "The probe: other agents' sign-in, keep-awake and Node paths"
plan: plan-13-release-1-3-0
status: planned
depends_on: []
test_commit: null
feat_commit: null
---

# P13-S1: The probe

From `lane/p13-int`, beside P13-T02. It measures what reading cannot settle and hands the
controller a report, `/tmp/peroun-briefs/p13-s1-report.md`; the controller writes the spec's
"From the probe" amendments from it. Nothing is committed to the product; probe scripts live in
`/tmp/peroun-p13-probe/`.

## Isolation (binding)

Every run uses a fresh temporary `HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `APPDATA`,
`LOCALAPPDATA`, `CLAUDE_CONFIG_DIR`, `CLAUDE_CODE_TMPDIR` and each agent's own configuration
variable under `/tmp/peroun-p13-probe/home-<n>/`; the keychain and credential stores denied (on
macOS a `security` shim on PATH that exits 1 and records its arguments; `DBUS_SESSION_BUS_ADDRESS`
pointed at nothing; Windows not probed here); `BROWSER` and the system opener replaced by a
recording script that writes the URL's host to a file and opens nothing; no network beyond
`127.0.0.1` (a proxy variable to a closed local port). **Never a real sign-in**: the probe stops
at the first browser request or printed code. An agent program absent from the machine is
reported "not installed", never installed globally (a `/tmp` npm prefix install with
`--ignore-scripts` is allowed for the seven table rows' packages, then deleted).

## 1. Other agents (spec A1)

For each row of `crates/peroun-agents/src/rows.rs` (`codex-acp`, `gemini`, `copilot`, `opencode`,
`qwen`, `vibe-acp`, `kimi`):

- the variable or argument that moves its configuration and sign-in folder, and whether any file
  is written outside it (list the temporary home after the run);
- its sign-in commands (`--help` output, ACP `initialize`'s `authMethods`), which of them opens
  the browser (recorded) or prints a code;
- a status answer with no sign-in: command, exit code, output, time; whether it reaches the
  network (the closed proxy shows it);
- sign-out: a command, or only the folder's removal;
- the pass or fail against A1's four rules, and for a pass the `AccountSpec` values of A2.

## 2. Keep-awake (spec K2), without sleeping the machine

Each hold at most 10 s, then released and checked released:

- macOS: a small Rust or Swift script creating `PreventUserIdleSystemSleep` and
  `PreventUserIdleDisplaySleep` assertions by name; `pmset -g assertions` shows each while held
  and not after; the process's exit releases them.
- Linux (the `cargo xtask linux` container): whether `systemd-inhibit` exists, what `--what=idle
  --mode=block sleep 30` does without a logind (exit code, message), and `systemd-inhibit
  --list` where a logind runs. Report what a hosted Linux runner has.
- Windows: reading only — the `windows` crate's `SetThreadExecutionState` signature under the
  `Win32_System_Power` feature at the locked version; the hosted runner's check is the lane's.
- The notification plugin's sound (spec C4): read `tauri-plugin-notification` 2.8.x's desktop
  source in the cargo registry: what `.sound(None)`, `.sound("default")` and no call do on macOS,
  Windows and Linux (the toast's silent flag, the sound hint).

## 3. Node paths (spec N1)

- The folders each version manager uses today (volta, nvm, nvm-windows, fnm, mise, asdf,
  nodenv, n, Scoop, winget's `OpenJS.NodeJS.LTS`), from their own documentation read as text;
  any folder the spec's table misses or names wrong.
- `node --version`'s output form across 20, 22, 24 and 26 (from the project's changelog text).
- Whether Homebrew casks accept `depends_on formula: "node"` with `depends_on macos: :sonoma` in
  one cask (`brew style` on a copy in `/tmp`, only if brew is present; no install).

## Report

One section per part above; a per-agent table (pass or fail, reason, `AccountSpec`); the
observed commands with their outputs trimmed; every deviation from the spec named with the
passage it changes. Under 250 lines.
