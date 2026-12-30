---
id: P10-T22
title: "The notify helper, its channel and the hook entries"
plan: plan-10-release-1-1
status: done
depends_on: [P10-T02]
test_commit: 85611cf26b455652d401a913de546f6412e917ef
feat_commit: 31df6245bfa8fd8e7ef80b671263795f99f26c20
---

# P10-T22: The notify helper, its channel and the hook entries

Lane M, first. Spec: Goal 21, Research R14, Section 20, Decisions 49 to 52; P10-S1 E10's ruling.
The owner asked that an agent run in a terminal tab notifies like a session.

## Files

- Modify: `crates/peroun-notify/src/{main,lib}.rs`, `app/src-tauri/src/notify_channel.rs`,
  `app/src-tauri/src/config/notify_hooks.rs`
- Tests: new `crates/peroun-notify/tests/helper.rs`, `app/src-tauri/tests/{notify_channel,
  notify_hooks}.rs`
- Changelog: `changelog.d/terminal-notify-core.added.md`

## Behaviour

- **The helper** (`peroun-notify waiting|finished`): reads `PEROUN_TERMINAL_TAB` (at most 64
  characters of `[A-Za-z0-9_-]`, else none), finds the channel (the socket path or pipe name from
  the user's app data folder, as the core names it), connects within `NOTIFY_CONNECT_MS`, writes
  one line `{"kind":"waiting"|"finished","tab":<id>|null}\n`, and exits 0; any failure, a missing
  Peroun included, exits 0 at once. It prints nothing, reads no standard input and no other
  variable, and never waits on Peroun's answer. With `PEROUN_SESSION` set (a session Peroun's
  sidecar started, which Peroun already notifies for) it exits 0 without connecting.
- **The channel** (`notify_channel::start`): a Unix socket made in a folder of mode 0700 with the
  socket at 0600 (an older socket file of the same name removed only when no one listens), or on
  Windows a named pipe whose security descriptor allows the current user only, refusing remote
  clients. Per connection: one line, at most `NOTIFY_MSG_MAX` bytes within `NOTIFY_READ_MS`;
  `kind` one of the two; `tab` one of the pty ids Peroun opened (`PtyHub::list`), or null; past
  `NOTIFY_RATE_MAX` a second, calls are dropped. A valid call emits `terminal-attention { tab,
  kind }`; a null tab only when "Also from other terminals" is on (the core keeps the switch).
  The socket's path is checked against the system's limit (104 bytes on macOS, 108 on Linux);
  past it, the channel and the helper both use `peroun-<uid>/n.sock` under the system's temporary
  folder, made and checked the same way (the folder the user's own, 0700, not a link).
- **The switches' state** (`notify_hooks_state`): `on` when both of Peroun's entries are in the
  agent's user settings, `others` from the core's flag. `notify_others_set(on)` sets the flag and
  writes `notify.json` whole (a temporary file renamed over it), so it outlives a restart.
- **The hook entries** (`notify_hooks_preview(on)`, `notify_hooks_apply(previewId)`): on, two
  entries in the agent's user settings through Plan 8's hook editor, in the shape P10-S1 E10 ruled:
  event `Notification` and event `Stop`, each one command hook `"<absolute helper path>" waiting`
  (or `finished`), no matcher; the preview is Plan 8's, applied by Plan 8's write rule (backup,
  read-only levels refused). Off removes every hook entry whose command's program has the helper's
  file name and whose one argument is `waiting` or `finished`, and nothing else; the preview shows
  exactly what goes. An entry already there is not added twice.

## Interfaces

```rust
// crates/peroun-notify/src/lib.rs
pub const NOTIFY_MSG_MAX: usize = 256;
pub const NOTIFY_READ_MS: u64 = 1_000;
pub const NOTIFY_CONNECT_MS: u64 = 200;
pub const NOTIFY_RATE_MAX: u32 = 20;
pub enum Kind { Waiting, Finished }
pub struct Call { pub kind: Kind, pub tab: Option<String> }
pub fn encode(call: &Call) -> String;
pub fn decode(line: &[u8]) -> Option<Call>;
pub fn channel_path(data_dir: &Path) -> PathBuf;              // the socket, or the pipe name
pub fn channel_path_with(data_dir: &Path, temp: &Path, uid: u32, max: usize) -> PathBuf;
// app/src-tauri/src/notify_channel.rs
pub fn start(data_dir: &Path, known_tab: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    others: Arc<AtomicBool>, emit: Arc<dyn Fn(Call) + Send + Sync>) -> std::io::Result<Stop>;
// app/src-tauri/src/config/notify_hooks.rs
pub fn notify_hooks_preview_with(deps: &ConfigDeps<'_>, helper: &Path, on: bool)
    -> Result<Preview, String>;
#[derive(Serialize)] pub struct HooksState { pub on: bool, pub others: bool }
pub fn notify_hooks_state_with(deps: &ConfigDeps<'_>, helper: &Path, others: bool)
    -> Result<HooksState, String>;
```

## Tests

Rust, `crates/peroun-notify/tests/helper.rs`: `the_helper_sends_kind_and_tab_only` (a fake channel
in a temporary folder), `the_helper_exits_zero_without_peroun`, `the_helper_prints_nothing`,
`the_helper_gives_up_after_200_ms` (a channel that accepts and never reads; margin 2 s),
`the_helper_stays_silent_in_peroun_s_own_sessions` (`PEROUN_SESSION=1`; the fake channel sees no
connection).

Rust, `app/src-tauri/tests/notify_channel.rs`: `the_channel_is_the_user_s_only` (Unix: modes 0700
and 0600), `the_channel_refuses_unknown_kinds_and_tabs`, `the_channel_caps_size_time_and_rate`
(256 and 257 bytes; 20 and 21 calls in a second, an injected clock),
`other_terminals_count_only_when_allowed`, `a_long_data_folder_falls_back_to_a_short_socket`
(103, 104 and 105 bytes through `channel_path_with`), `the_others_switch_outlives_a_restart`;
`#[cfg(windows)]` on the hosted runner
`the_pipe_admits_only_the_user`.

Rust, `app/src-tauri/tests/notify_hooks.rs`, settings under item 17's isolated home:
`hook_entries_preview_exactly_two`, `off_removes_only_peroun_s_entries` (other hooks byte for
byte), `a_moved_helper_is_still_found_and_removed`, `read_only_levels_are_refused`,
`the_state_reports_both_switches` (none, one and both entries; the flag on and off).

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P10-T22)`.
- [ ] Implementer until green; `cargo xtask check`; the hosted runners' results; `feat(P10-T22)`.
- [ ] Reviewer: spec compliance, the test diff empty, the gate.

## From P10-S1

P10-S1's rulings (spec, Amendments from P10-S1) hold over the passages above.

- **The entries (P11).** Plan 8's editor puts a `Stop` entry into the existing `Stop` group's
  `hooks` list as `{"type":"command","command":"\"<path>\" finished"}`, and a `Notification` entry
  in a new group when there is none; removal is byte for byte. Find Peroun's entries by the
  helper's file name and argument in any group. The hook's standard input holds the reply's text;
  the helper reads none of it.
