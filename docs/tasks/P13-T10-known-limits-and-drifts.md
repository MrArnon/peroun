---
id: P13-T10
title: "Known limits and drifts"
plan: plan-13-release-1-3-0
status: done
depends_on: [P13-T02, P13-T07]
test_commit: f179b9582ae996ef835305091ba4e4093fb3e6c1
feat_commit: cec3f7c2114cb9daa5b9b6fef1ecb55b038a259e
---

# P13-T10: Known limits and drifts

Lane H, branch `lane/p13-h` from `lane/p13-int` after the merges of P13-T02 and P13-T07. Spec L1 and
L4 (L2 is
lane A's, L3 lane B's, A6 lane C's). Runs on the hosted runners (`ci/p13-h`) before its merge:
the pty hub differs on Windows.

## Files

- Modify: `app/src-tauri/src/pty.rs` (`write_secret`, its backlog rule), `app/ui/src/
  releaseLimits.ts` (`ACCOUNT_TAB_KEEP_MS` leaves it), `app/ui/src/profiles/SignInGuide.tsx`
  (defines the constant itself), `app/ui/src/chat/tool-card.css` (the name's
  floor), `docs/specs/2026-12-31-release-1-2-0.md` (B4, D4 wording), `docs/tasks/P12-T02-the-
  sign-in-in-the-core.md` (A4 line, test list), `docs/tasks/P12-T03-the-sign-in-page.md`
  (+5,000 ms wording), `docs/specs/2027-01-12-release-1-1-1.md` (Intent: 1.3.0),
  `docs/tasks/P2-T16-manual-checks-on-a-real-desktop.md` (the tool-rows row)
- Changelog: `changelog.d/known-limits.fixed.md`

## Behaviour

- **L1.** `write_secret` queues the bytes like `write` but marks the queued item secret: after
  the write to the pty its buffer is zeroed (`fill(0)`) before it is dropped; a failed write
  zeroes it too. After a secret write the hub's backlog (`pty.rs:144,371-372`), kept until the
  tab view attaches, drops the next output line when that line, with VT/ANSI sequences and CR/LF
  removed, contains the written bytes with their line end removed, looked for within the next
  4 KiB of output (DR-RR-S-I5); otherwise nothing is dropped. The match is the pure
  `echo_matches(line: &[u8], written: &[u8]) -> bool` P13-T02 stubbed and re-exported. The view
  still shows the live output once
  attached.
- **L4 text.** Spec B4 and D4 and P12-T03: "the first follow-up call at +5,000 ms or once the
  guide's last call has answered, whichever is later". P12-T02: the A4 line as amendment F1 says
  (the in-flight answer used only when it reads signed in) and its test list names the two
  guard tests the 1.2.0 fix wave added, by their names in `account_native.rs`. Plan 11's
  Intent: "moved to 1.3.0".
- **L4 first chunk.** `ACCOUNT_TAB_KEEP_MS` is defined in `SignInGuide.tsx` itself, not in
  `releaseLimits.ts`; the first chunk loses its 11 B.
- **L4 narrow view.** `.tool-name` gets `min-width: min(4ch, 100%)`, so a name never reaches 0 px
  in a chat view about 111 px wide; the summary's floor rule of 1.2.0's O2 is kept.
- **P2-T16 row**: "Tool rows in a narrow chat view (about 120 px): each name shows at least its
  first letters, the counts' tooltip holds them" under the 1.3.0 list.

## Tests

`app/src-tauri/tests/pty_secret.rs` (the hub over a fake terminal program, as
`commands.rs`'s `fake_terminal` builds one):

- `a_secret_write_reaches_the_program`: the fake echoes what it read to a file, not to its
  output: the file has the bytes.
- `a_secret_write_is_never_in_the_backlog`: the fake reads one line without printing it itself
  (the terminal's echo is the only copy), then prints `after`: the backlog read at attach (the
  hub's existing call) holds `after` and not `FAKE-CODE-1234`.
- `an_unechoed_write_drops_nothing` (`#[cfg(unix)]`): the fake turns the terminal's echo off first,
  then prints
  `after`: `after` is in the backlog.
- `a_plain_write_is_unchanged`.
- `echo_matches_unix_and_conpty` (pure): `FAKE-CODE-1234\r\n` and
  `\x1b[?25lFAKE-CODE-1234\x1b[?25h\r\n` match `FAKE-CODE-1234\r`; `other\r\n` does not.

`app/ui/tests/p13-leftovers/`:

- `the_first_chunk_has_no_tab_keep_constant`: `releaseLimits.ts` does not export
  `ACCOUNT_TAB_KEEP_MS` (the module's keys).
- `the_guide_still_keeps_its_tab_sixty_seconds` (the existing follow-up's bound, as 1.2.0 pins
  it, through the guide).
- `tool_names_keep_a_floor`: `tool-card.css`'s `.tool-name` rule holds `min-width`.

`app/ui/tests/p13-leftovers/docs.test.ts` reads the four docs as text: each holds the new
wording and none the old.

## Gate

`cargo xtask check --fast`; clippy; `cargo xtask windows-check`; targeted tests; `cd app/ui &&
npx vitest run && npx tsc --noEmit`; the hosted run on `ci/p13-h`.
