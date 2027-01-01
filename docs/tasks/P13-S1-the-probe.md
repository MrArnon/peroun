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

Running the seven agent programs at all needs the controller's ruling that allows P13-S1, and
only P13-S1, to run them (common-13 forbids the real agent CLI otherwise); the probe waits for it.

- **Install** as a separate step, network on: the npm rows into a `/tmp/peroun-p13-probe/npm`
  prefix with `--ignore-scripts` (a package that fetches its binary at install is run once with
  scripts, in that prefix only, and named); `vibe-acp` and `kimi` with `uv tool install` into a
  `/tmp` tool folder. Nothing global; all deleted at the end.
- **Every probe run** starts from `env -i` with an allowlist: `PATH` (the `/tmp` installs, then
  the system folders), `LANG`, `TERM`, and fresh temporary `HOME`, `XDG_CONFIG_HOME`,
  `XDG_DATA_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME`, `APPDATA`, `LOCALAPPDATA`, `TMPDIR` and
  each agent's own folder variable under `/tmp/peroun-p13-probe/home-<n>/`. The allowlist goes
  into the report.
- **Where**: the agent runs in the `cargo xtask linux` container (no keychain, no secret
  service). On macOS, only under `sandbox-exec` with a profile that denies `network-outbound`
  except to localhost, denies `process-exec` of `/usr/bin/open` and `mach-lookup` of the
  security server (`com.apple.SecurityServer`, `com.apple.securityd`), and logs every denial.
  Windows agent runs are not probed; a kind ships only on systems the probe passed (spec A2
  `systems`).
- **Never a real sign-in**: the probe stops at the first browser request (recorded by the
  opener script or a denial) or printed code. A program absent from the install is "not
  installed".

## 1. Other agents (spec A1)

For each row of `crates/peroun-agents/src/rows.rs` (`codex-acp`, `gemini`, `copilot`, `opencode`,
`qwen`, `vibe-acp`, `kimi`):

- the variable or argument that moves its configuration and sign-in folder (HOME, USERPROFILE
  and the XDG base variables do not count), and every file written outside it (the temporary
  home listed after the run);
- where it keeps a credential **when the credential store is available**: read its storage code
  (the keychain library it links or calls) and, on macOS, the sandbox's logged `mach-lookup`
  denials; whether a documented variable forces file storage in the folder (`fixed_env`);
- every variable it reads for credentials, endpoints, providers or folders (`clear_env`), from
  its documentation and source;
- its sign-in commands (`--help`, ACP `initialize`'s `authMethods`), which open the browser or
  print a code; a status answer with no sign-in (command, exit code, output, time, any denied
  network); sign-out (a command, or only the folder's removal);
- pass or fail against A1's five rules per system, and for a pass the full `AccountSpec`.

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
- For each shim folder (volta, mise, asdf, nodenv): whether `node --version` run from an empty
  folder fetches anything when no version is pinned or the pinned one is missing (read its
  documentation and source; a sandboxed run in the container with the network denied).
- `node --version`'s output form across 20, 22, 24 and 26 (from the project's changelog text).
- Whether Homebrew casks accept `depends_on formula: "node"` with `depends_on macos: :sonoma` in
  one cask (`brew style` on a copy in `/tmp`, only if brew is present; no install).

## Report

One section per part above; a per-agent table (pass or fail, reason, `AccountSpec`); the
observed commands with their outputs trimmed; every deviation from the spec named with the
passage it changes. Under 250 lines.
