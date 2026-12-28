---
id: P8-T15
title: "Hidden characters, one run rule and hunk headers"
plan: plan-8b-agent-configuration-follow-up
status: done
depends_on: [P8-T14]
test_commit: 9a78bf81c121208a36d991e84976c93a6eda0ff3
feat_commit: de545c96aa8367f1901251feb2005db53e1a974f
---

# P8-T15: Hidden characters, one run rule and hunk headers

Lane A, first. Plan: `docs/plans/plan-8b-agent-configuration-follow-up.md`; spec Sections 4, 5 (One
rule) and 7. Three findings of Plan 8's final review: one list of hidden characters, one rule for
which hooks can be test-run, and git's function context in the previews' own hunk headers.

## Files

- Modify: `crates/peroun-cli/src/text.rs` (`is_invisible_format`),
  `crates/peroun-config/src/hooks.rs` (`Hook::run_shell` and its lines only),
  `app/src-tauri/src/config/confirm.rs` (`hidden` only), `app/src-tauri/src/config/consent.rs`
  (`shown` only), `app/src-tauri/src/config/diff.rs`
- Tests: new `crates/peroun-cli/tests/tag_characters.rs`, `crates/peroun-config/tests/run_rule.rs`,
  `app/src-tauri/tests/config_shared_rules.rs` (reads `fixtures/config/diff/`). Plan 8 tests the
  new rule changes, which the test author updates in `test(P8-T15)`:
  `crates/peroun-config/tests/code_identity.rs` (its `"powershell"` case becomes `"zsh"` with
  `TEXT_RUN_UNKNOWN_SHELL`, a `"powershell"` hook is added with no refusal, and the import of the
  removed `TEXT_RUN_SHELL` goes) and `app/src-tauri/tests/config_final_host.rs` (in its refused
  members, `{ "shell": "powershell" }` becomes `{ "shell": "zsh" }`). The test author
  deletes lane A's stub tests, `crates/peroun-config/tests/smoke_8b_a.rs` and
  `app/src-tauri/tests/config_stubs_8b_a.rs`, in the `test(P8-T15)` commit
- Changelog: `changelog.d/config-hunk-headers.changed.md` ("Previews made without git show the
  same hunk headers as git.")

## Behaviour

- **Hidden characters.** `is_invisible_format(c)` is also true for U+E0000 to U+E007F.
  `confirm.rs`'s `hidden(c)` is `is_invisible_format(c)` alone (its caller `shown` keeps its own
  `is_control` test, which spares `\n` when `line_ends_too` is false); `consent.rs`'s `shown` tests
  `c.is_control() || is_invisible_format(c)` and nothing else. Their output for every character is
  what 0.11.0 gave.
- **The run rule.** `Hook::run_shell` refuses, in this order, with these lines: a type other than
  `command` (`TEXT_RUN_ONLY_COMMAND`), no command (`TEXT_RUN_NO_COMMAND`), an event outside
  `HOOK_EVENTS` (`TEXT_RUN_UNKNOWN_EVENT`, "Peroun does not know this hook's event"), an `args`
  member (`TEXT_RUN_ARGS`), a `shell` member that is not the string `"bash"` or `"powershell"`
  (`TEXT_RUN_UNKNOWN_SHELL`); else it answers `Default` (no `shell`), `Bash` or `PowerShell`. The
  crate's `TEXT_RUN_SHELL`, which P8-T14's stub still used, is removed; no code names it after.
  `run_refusal` is `run_shell().err()` and `runnable` its negation. The overview and `hook_run_with`
  already call it (P8-T14); whether the program exists is decided at the run.
- **Function context.** `function_context(old_lines, first)` scans `old_lines[..first]` from the
  end for the first line whose first byte is an ASCII letter, `_` or `$`, drops its line end and
  trailing whitespace (`' '`, `'\t'`, `'\r'`, `'\x0b'`, `'\x0c'`), and cuts it to
  `MAX_FUNC_CONTEXT_BYTES` bytes at the last character boundary at or below; `None` when no line
  qualifies. `line_diff` writes each hunk's header as `@@ -a,b +c,d @@` and, when the context is
  `Some(text)`, a space and `text`; `first` is the hunk's first old line (its start minus one,
  zero-based). Everything else `line_diff` answers is unchanged. If P8-S2's E2 ruled the rule
  differently, its amendment is followed.

## Interfaces

Copied verbatim from P8-T14:

```rust
pub fn is_invisible_format(c: char) -> bool;                              // peroun_cli::text
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookShell { Default, Bash, PowerShell }                          // peroun_config::hooks
impl Hook { pub fn run_shell(&self) -> Result<HookShell, &'static str>;
    pub fn run_refusal(&self) -> Option<&'static str>; pub fn runnable(&self) -> bool; }
pub fn hooks_of(level: Level, folder: Option<&Path>, value: &Value) -> Vec<Hook>;   // Plan 8
pub fn line_diff(old: &str, new: &str) -> Option<Vec<Hunk>>;              // config::diff
pub fn function_context(old_lines: &[&str], first: usize) -> Option<String>;
pub fn confirm_text(changes: &[CodeChange]) -> String;                    // config::confirm
pub fn run_text(command: &str, shell: &str) -> String;
pub fn overview_with(deps: &OverviewDeps, folder: Option<&str>) -> Result<ConfigOverview, String>;
pub fn hook_run_with(deps: &ConfigDeps<'_>, temp: &Path, hook_id: &str, sample: &str)
    -> Result<Option<HookRun>, String>;
pub const MAX_FUNC_CONTEXT_BYTES: usize;                                  // config::types (host)
```

`Hunk` is the Changes view's type (`header`, `old_start`, `old_lines`, `new_start`, `new_lines`,
`lines`).

## Tests

- `tag_characters_are_invisible_format` (`crates/peroun-cli/tests/tag_characters.rs`): U+E0000,
  U+E0041 and U+E007F are; U+DFFFF and U+E0080 are not; every character 0.11.0 named still is.
- `clean_strips_tag_characters`: `clean` and `clean_line` drop a tag sequence spelling hidden text
  between two words, and keep the words.
- `program_paths_with_tags_are_refused`: `peroun_agents`' custom program check refuses a path
  holding U+E0041, as it refuses a bidirectional control.
- `confirmations_show_tags_as_codes_unchanged` (`app/src-tauri/tests/config_shared_rules.rs`):
  `confirm_text` and `run_text` show U+E0041 as `<U+E0041>`, a bidirectional control and a control
  character as before, a `\n` inside a command kept as a line where 0.11.0 kept it, and plain
  text unchanged; the output for a fixed set of strings equals 0.11.0's, byte for byte.
- `run_shell_by_member` (`crates/peroun-config/tests/run_rule.rs`): no `shell` is `Default`,
  `"bash"` is `Bash`, `"powershell"` is `PowerShell`.
- `run_refusal_is_run_shell_err`: for hooks of each refused shape (a `prompt` hook, no command, an
  unknown event, `args`, `shell: "zsh"`, `shell: 1`), the line, in the order Behaviour gives when
  two apply.
- `unknown_shells_are_refused_with_the_line`: `TEXT_RUN_UNKNOWN_SHELL` for `"zsh"`, `""` and
  `"BASH"`.
- `overview_and_run_share_the_rule`: over a temporary config directory with hooks of each shape,
  each overview row's `runnable` equals `run_refusal().is_none()` for its hook, and
  `hook_run_with` on a refused one answers the same line before any confirmation is asked (a fake
  `Consent` that records calls).
- `hunk_headers_match_git`: for every pair in `fixtures/config/diff/`, the headers `line_diff`
  writes equal git's recorded headers byte for byte, and so do the hunks' ranges.
- `function_context_takes_the_old_text`: a heading-like line present only in the new text is
  never the context.
- `function_context_is_cut_at_a_boundary`: a context line of 81 bytes ending in a two-byte letter
  is cut to 79 or 80 bytes, never inside the letter; one of exactly 80 bytes is kept whole;
  trailing spaces and a `\r` are dropped.
- `no_context_before_the_first_line`: a change on the first line has no context, and the header
  ends at the second `@@`.
- Test support: the `test(P8-T15)` commit deletes `crates/peroun-config/tests/smoke_8b_a.rs` and
  `app/src-tauri/tests/config_stubs_8b_a.rs`.

## Steps

- [ ] Test author (blind): the tests above, from this file, the spec and the fixtures; delete lane
  A's stub tests in the same commit.
- [ ] Implement until green; `cargo xtask check`.
- [ ] Commits `test(P8-T15): …` and `feat(P8-T15): …`; review; set this task `done`.
