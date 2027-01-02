---
id: P14-T05
title: "Core leftovers: the hold, the echo and the Parquet guard"
plan: plan-14-release-1-3-1
status: todo
depends_on: [P14-T02]
test_commit: null
feat_commit: null
---

# P14-T05: Core leftovers: the hold, the echo and the Parquet guard

Lane C, branch `lane/p14-c` from `lane/p14-int` after P14-T02's merge. Spec L5, L6, L8, L9, L10
and L11 (items 6, 7, 9 to 12): the core Minors of 1.3.0's final review. Runs on the hosted
runners (`ci/p14-c`, Windows for L8) before its merge.

## Files

- Modify: `app/src-tauri/src/power.rs` (L5's body, L11), `app/src-tauri/src/pty.rs` (L6, L8,
  L10), `crates/peroun-tables/src/**` (L9)
- Changelog: `changelog.d/known-limits-core.fixed.md`

## Behaviour

- **L5**: `chat_source` keeps the source; `tick()` and `chat_running` both read it when set, so
  the count a tick sees is the host's current `running_count`; with the count 0 and no window
  work, the hold goes after the settle as today. `chat_running(n)` without a source keeps today's
  meaning (the tests' fakes).
- **L11**: the Linux backend finds `cat` in the same folders as `systemd-inhibit` (`/usr/bin`,
  `/bin`, then the absolute `PATH` folders) and passes its path; with no `cat`, the backend is
  missing with the note "Keeping awake needs cat, which was not found." (spec DR-F Minor 10; the
  systemd-inhibit note is unchanged) and never holds.
- **L6**: past the 4 KiB look, the echo watch also compares the unfinished last line of the held
  output with `echo_matches`; a match cuts that line as a finished one is cut; no match keeps it.
- **L8** (Windows): a repaint watch keeps the last unfinished line of one read (at most the
  written length plus 256 bytes of escape room) and matches it joined with the next read; a split
  echo is cut, a line without the code is kept.
- **L10**: each copy the watch makes while matching (the stripped line, the written bytes without
  their line end, L8's kept tail) lives in a buffer the watch owns and is zeroed before it is
  freed or reused.
- **L9**: before a dictionary page is decoded, its decoded size (values × the physical width;
  for byte arrays the sum of the lengths the guard reads from the page) is checked against the
  column's cap; past it the file reads unreadable with the guard's line, never decoded.

## Tests

- `app/src-tauri/tests/power_count.rs`: `a_late_stale_count_is_corrected_by_the_next_tick` (a
  source answering 0 while `chat_running(1)` came last: released after the settle);
  `without_a_source_the_count_is_as_sent`.
- `app/src-tauri/tests/power_linux_cat.rs` (`cfg(target_os = "linux")`, fixture folders only):
  `cat_is_found_beside_the_inhibitor`; `no_cat_means_missing_with_the_note`.
- `app/src-tauri/tests/pty_echo_open_line.rs`: `an_echo_on_an_open_line_past_the_look_is_cut`;
  `an_open_line_without_the_code_stays`.
- `app/src-tauri/tests/pty_secret.rs`, new tests only: `a_repaint_split_across_two_reads_is_cut`
  (`cfg(windows)`, hosted); `a_split_line_without_the_code_is_kept`.
- L10 has no blind test (the copies are private): the implementer adds
  `matching_copies_are_zeroed` to `pty.rs`'s own test module, and the reviewer reads it.
- `crates/peroun-tables/tests/parquet_dictionary_size.rs`: hand-built files:
  `a_fixed_width_dictionary_past_the_cap_is_refused`;
  `a_byte_array_dictionary_past_the_cap_is_refused`; `a_dictionary_within_the_cap_reads`; the
  60.x tests unchanged and green.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; targeted cargo tests; the
hosted run on `ci/p14-c`.
