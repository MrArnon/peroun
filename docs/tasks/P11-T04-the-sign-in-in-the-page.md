---
id: P11-T04
title: "The sign-in in the page"
plan: plan-11-release-1-1-1
status: done
depends_on: [P11-T02]
test_commit: 3261906b28885feef52eee7baf05289a62a36d68
feat_commit: 2f334df64b295b501e634c29190cd7566ce78458
---

# P11-T04: The sign-in in the page

Lane B. Spec: Goals 1 to 6; Sections 1 to 4 (their exact text is this task's); Decisions 4 to 6,
9 to 13; the Amendments from P11-S1 (they hold over this file). The owner asked for a sign-in that
closes on its own and, where a code is needed, a guide that says where it is, how it is given and
what happens next.

## Files

- Modify: `app/ui/src/profiles/{AccountSignIn,ProfileForm,ProfilesPanel}.tsx`,
  `app/ui/src/profiles/account.css`
- Create: `app/ui/src/profiles/SignInGuide.tsx` (replacing P11-T02's stub),
  `app/ui/src/profiles/signInGuide.css`
- Tests: new `app/ui/tests/p11-sign-in/**`; 1.1.0's `app/ui/tests/{p10-account,p10-fx-ui}/**`
  updated where they pin the plain fallback notice, "Copy" on the waiting line or the kinds'
  labels (each named in the report; `p10-account/ends.test.tsx`'s "Open again" case is P11-T02's,
  spec A44); deletes
  `app/ui/tests/interfaces-11/lane-b.test.ts`
- Changelog: `changelog.d/sign-in-guide.changed.md`

## Behaviour

The spec's Amendments from the design review (A1, A3, A4, A8, A10, A15, A17, A19, A22, A23, A27,
A28, A30, A33, A35, A37, A41, A47, A48, A51) are part of this file; the spec's Sections 1 to 4
are the word-for-word source as they now read.

- **The choices**: with exactly one choice (the plain login, `PLAIN_CHOICE`, or one listed option)
  the panel skips the choice step and starts it; an answer "The agent did not answer; try again."
  shows with "Try again" (asking the choices again), never a terminal.
- **"Signing in…"**: a module-level record keeps, per connection, the sign-in in progress (a hidden
  run's `loginId` or a tab's `ptyId`); while it lasts every row and card of that connection reads
  "Signing in…" with "Cancel" (a hidden run) or "Show the guide" (a tab). The record is per window;
  in another window "Sign in…" gets the running run's `loginId` from the core, follows it and
  reads "Signing in…" too.

- **The waiting panel** reads as the spec's Section 2 writes it, word for word: the status line,
  the line, "Open the page again" and "Cancel", and the disclosure "The page shows a code
  instead?", closed first, which loads `SignInGuide` (lazy) for its body.
- **"Open the page again"** calls `accountSignInCancel(loginId)` then `accountSignIn(connection,
  choiceId)` with the same choice, follows the new `loginId`, ignores the old one's events, and
  says "A new sign-in page opened; use that one." The waiting line shows no address and no
  "Copy"; `accountSignInOpen` is no longer called.
- **The code part** (`SignInGuide` with a `loginId` target): steps 1 to 4 as written; the field
  "Paste the code"; "Paste" reads `navigator.clipboard.readText()` into the field and sends; a
  refused read focuses the field and shows the spec's line; Enter in the field sends what it
  holds. The page checks the code's shape as the core does (`ACCOUNT_CODE_MIN` to
  `ACCOUNT_CODE_MAX` printable ASCII characters after trimming; a code that fails shows "This does
  not look like a sign-in code." and sends nothing; the core also binds it to the run's state), then
  calls
  `accountSignInCode(loginId, code)`, empties the field, shows "Checking the code…" and disables
  the field and Paste from the send until `codeRefused`, `done`, `failed` or a new prompt; a
  refusal from the core shows its text ("The sign-in is not waiting for a code.", "Peroun has not
  seen this sign-in's address; press Start again.", or "This code belongs to another sign-in
  page." with "Finish in a terminal instead", which opens the sign-in tab with its guide). The field
  has
  `autoComplete="off"`, `autoCorrect="off"`, `autoCapitalize="off"`, `spellCheck={false}` and no
  `name`. Step 4 shows the printed address (the event's `url`) in a code span with "Copy address",
  and is left out until a `url` arrives; a `url` event with `noBrowser: true` opens the code part
  at step 4 (without it the part stays folded). Paste sends at once while the binding is in force;
  if P11-S1 rules no binding, Paste only fills the field and Enter sends it.
- **Outcomes:** `done` closes the panel (or the card's inline flow), refreshes the row and calls
  `onSignedIn` (a waiting session starts and sends its kept message, as 1.1.0); `codeRefused`
  shows the spec's alert with "Start again" (the restart above) and "Cancel"; `failed` as 1.1.0.
- **The terminal's guide** (`SignInGuide` with a `ptyId` target): on `fallback`, and when
  `account_sign_in_terminal` opened a tab, the tab opens focused (1.1.0's `TerminalOpener`) and
  the guide shows as the spec's Section 3 writes it (the agent's words in quotation marks), a
  non-modal region labelled "Finish signing in", mounted by the outer `AccountSignIn` of the row
  or card that started it and portalled to the top right, below the in-window notices; the plain
  `FALLBACK_NOTICE` goes. With `login: false` its first line is the `/login` line and it has no
  field: steps 1, 2 and 4 and "Paste the code in the terminal and press Enter." With `login: true`
  the field types through `accountSignInTabCode(ptyId, code)`; the core's refusal ("Paste it in
  the terminal") shows in place. Every `ACCOUNT_STATUS_POLL_MS` while it shows, and when the tab's
  pty ends, it asks `accountAuthStatus(connection, true)` and `accountSignInTabState(ptyId)`
  (an error answer means nothing is known yet): the
  state's `address` fills step 1's code span with "Copy address" (left out while `null`);
  `refused` shows Section 2's refused-code alert with "Start again"; `signedIn` closes it,
  refreshes the row and calls `onSignedIn`; an end other than 0 while not signed in shows the
  spec's line with "Start again" (a new terminal sign-in). "Show the terminal" calls
  `TerminalOpener.focus(ptyId)`; "Close" hides the guide and stops its asks. When the row or card
  unmounts the guide closes and the tab stays; shown again while the tab runs, the row reads
  "Signing in…" with "Show the guide", which brings it back.
- **Item 3's fix**: as P11-S1's E3 ruling names it, if it lands in the page.
- **The connection form** (`ProfileForm.tsx`): the kinds' labels and the hint's first sentence as
  the spec's Section 4 writes them, with the literal command `claude` in a code span.
- **Nothing starts on its own** (`ProfilesPanel.tsx`, `AccountSignIn.tsx`): saving an account
  connection, or "Add a subscription account", calls no sign-in, choices or terminal command;
  the row shows the core's status (for a fresh connection "Not signed in", from the core with no
  run) and "Sign in…".
- No brand in any text; agent commands only in code spans.

## Tests

UI tests, `app/ui/tests/p11-sign-in/`, mocking `../../src/profiles/accountApi` and `../../src/api`
as the 1.1.0 account tests next to them do; elements by role and accessible name:

- `the_panel_reads_as_the_spec_says` (every string of Section 2's waiting part),
  `the_code_part_is_folded_first`, `one_choice_starts_at_once`, `a_slow_agent_offers_try_again`,
  `step_four_waits_for_an_address`.
- `paste_reads_the_clipboard_and_sends`, `a_refused_clipboard_focuses_the_field`,
  `enter_sends_the_typed_code`, `checking_disables_the_field`.
- `signed_in_closes_and_starts_the_waiting_session`, `a_refused_code_offers_start_again`,
  `not_a_code_sends_nothing` (7 and 513 characters, an inner space, a non-ASCII character, empty).
- `the_field_keeps_nothing` (its four attributes and no `name`).
- `open_the_page_again_restarts` (cancel then sign in with the same choice; the old id's events
  ignored), `no_copy_on_the_waiting_line`, `the_printed_address_is_named_as_the_code_page`.
- `a_fallback_shows_the_guide_not_the_notice`, `the_guide_reads_as_the_spec_says` (every string of
  Section 3), `the_guide_types_into_its_tab`, `the_guide_asks_the_status_and_closes` (fake timers
  at `ACCOUNT_STATUS_POLL_MS`), `an_ended_tab_offers_start_again`,
  `an_agent_without_login_gets_the_slash_login_line`, `a_login_false_guide_has_no_field`,
  `the_guide_names_the_printed_address`, `the_guide_says_a_refused_code`,
  `show_the_terminal_focuses_the_tab`, `the_guide_comes_back_after_the_row_unmounts`.
- `the_row_reads_signing_in` (a hidden run and a tab),
  `a_second_window_follows_the_running_sign_in` (the core answers the running id).
- `a_foreign_code_offers_a_terminal`, `no_browser_opens_step_four`, `the_guide_asks_with_during`,
  `the_field_waits_for_the_outcome`, `paste_fills_only_without_a_binding` (the no-binding
  setting).
- `kinds_name_the_default_agent`, `saving_an_account_starts_no_sign_in`.
- `the_code_is_never_stored`: after a send, neither `localStorage`, `sessionStorage`, the field
  nor any rendered text holds the code.
- `the_guide_is_lazy`: `AccountSignIn` imports `SignInGuide` only through `lazy()`.

## Amendments from P11-S1

The spec's Amendments from P11-S1 hold over this file where they differ:

- **P3.** The guide quotes the agent's "If the browser didn't open, visit:" and its paste prompt,
  "Paste code here if prompted >", as every version probed prints them.
- **P5.** `the_guide_closes_when_signed_in_elsewhere` (the tab state's status reads `signedIn`:
  the guide closes, the row reads "Signed in") and `a_second_sign_in_shows_the_first` (a second
  "Sign in…" for a connection with a sign-in in progress shows that one, A22).
- **P6.** No binding: Paste only fills the field and Enter sends it (`paste_fills_only_without_a_binding`
  is the rule, `paste_reads_the_clipboard_and_sends` becomes `paste_reads_the_clipboard_into_the_field`);
  the page's shape check adds exactly one `#` with a character on each side; the texts "This code
  belongs to another sign-in page." and "Peroun has not seen this sign-in's address…" and their
  "Finish in a terminal instead" go.
- **P8.** The code part stays folded until the owner opens it; no `noBrowser` arrives.
- **P13.** Headless Chromium reads the clipboard with the permission granted and refuses without;
  headless WebKit refuses: `a_refused_clipboard_focuses_the_field` is WebKit's path.

## Steps

- [ ] Test author (blind): the tests above; they fail; `test(P11-T04)` (deleting `lane-b.test.ts`).
- [ ] Implementer until green; `cd app/ui && npx vitest run && npx tsc --noEmit`, `cargo xtask
  check --fast`; the budgets of `AccountSignIn`, `SignInGuide` and `ProfileForm` held;
  `feat(P11-T04)`.
- [ ] Reviewer: spec compliance (word for word), the test diff empty, the code never kept, the
  gate.
